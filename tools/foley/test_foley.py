"""No model, hub or game installation needed. Codec tests use ffmpeg when available."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

import numpy as np
from scipy.io import wavfile

import assets
import dsp
import recipes
import showcase


class Foley(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.tick = np.zeros(4410)
        self.tick[441] = .5

    def test_isolate_timing_and_silence(self):
        two = np.r_[self.tick, -self.tick]
        self.assertEqual(dsp.stats(two)["onset_ms"], 10)
        self.assertEqual(dsp.apply(two, ["isolate=2,-30,50,0"]).tolist(), [-.5])
        self.assertEqual(len(dsp.apply(two, ["trim=-45,0"])), 4411)
        for fx in ["isolate=3,-30,50", "cut=100,10", "gain=nan", "eq=800", "oops"]:
            with self.assertRaises(ValueError):
                dsp.apply(two, [fx])
        with self.assertRaises(ValueError):
            dsp.trim(np.zeros(50))

    def test_preserve_pcm16_and_refuse_clipping(self):
        original = np.arange(-32768, 32768, dtype=np.int16)
        np.testing.assert_array_equal(dsp.pcm(dsp.mono(44100, original)), original)
        for bad in [np.zeros(1), np.array([np.inf]), np.array([1.001])]:
            with self.assertRaises(ValueError):
                dsp.pcm(bad)

    def test_stereo_resampling_and_peak(self):
        source = np.tile([.5, 0.], (4800, 1))
        audio = dsp.mono(48000, source)
        self.assertEqual(len(audio), 4410)
        self.assertAlmostEqual(audio.mean(), .25, places=4)
        self.assertEqual(dsp.stats(dsp.peak(audio, -3))["peak_dbfs"], -3)

    def test_recipe_resolves_relative_files_and_places_onsets(self):
        wavfile.write(self.root/"tap.wav", dsp.RATE, self.tick.astype(np.float32))
        audio = assets.render({"layers": [{"file": "tap.wav"},
                                         {"file": "tap.wav", "at": 50, "fx": ["gain=-6"]}]}, self.root)
        self.assertEqual(np.flatnonzero(audio).tolist(), [441, 2646])
        self.assertAlmostEqual(audio[2646], .5*dsp.db(-6))

    def test_synthesis_and_effects_are_repeatable(self):
        for kind in ["sine", "noise", "engine"]:
            recipe = {"layers": [{"synth": {"kind": kind, "ms": 250, "start_hz": 60,
                                            "end_hz": 215}}]}
            audio = assets.render(recipe)
            fx = ["grains=200,20,60,3,9", "pitch=2", "highpass=80", "lowpass=5000",
                  "eq=800,3", "compress", "tremolo=10", "crush", "drive", "reverse",
                  "delay", "reverb", "limit", "fade", "peak=-3"]
            out = dsp.apply(audio, fx)
            self.assertTrue(len(out) > len(audio))
            self.assertEqual(dsp.stats(out)["peak_dbfs"], -3)
            np.testing.assert_array_equal(out, dsp.apply(assets.render(recipe), fx))

    def test_pitch_and_loop_lengths(self):
        self.assertEqual(len(dsp.pitch(self.tick, 12)), 2205)
        ramp = np.linspace(-1, 1, len(self.tick))
        loop = dsp.loop(ramp, 10)
        self.assertEqual(len(loop), 3969)
        self.assertAlmostEqual(loop[0]-loop[-1], ramp[1]-ramp[0])

    def test_bank_indices_and_bad_names(self):
        audio, info = assets.pack([("b", self.tick), ("a", -self.tick)])
        for name, sign in [("a", -1), ("b", 1)]:
            start, count = info["clips"][name]
            np.testing.assert_array_equal(audio[start:start+count], sign*self.tick)
        with self.assertRaises(ValueError):
            assets.pack([("a", self.tick)]*2)

    @unittest.skipUnless(shutil.which("ffmpeg"), "no ffmpeg")
    def test_compressed_exports_and_timing(self):
        x, info = assets.pack([("a", self.tick), ("b", -self.tick)])
        for ext in ["flac", "ogg"]:
            file = self.root/f"bank.{ext}"
            assets.save(file, x, info)
            raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(file),
                                           "-f", "s16le", "pipe:1"])
            decoded = np.frombuffer(raw, dtype="<i2")
            if ext == "flac":
                np.testing.assert_array_equal(decoded, dsp.pcm(x))
            for start, count in info["clips"].values():
                self.assertEqual(np.argmax(np.abs(decoded[start:start+count])), 441)

    def test_cli_writes_metadata_and_protects_source(self):
        src, dst = self.root/"raw.wav", self.root/"cue.wav"
        wavfile.write(src, dsp.RATE, self.tick.astype(np.float32))
        cli = [sys.executable, str(Path(__file__).parent.resolve()), "process", str(src),
               "--fx", "trim", "peak=-3", "-o", str(dst)]
        result = subprocess.run(cli, capture_output=True, text=True, check=True)
        meta = json.loads(assets.index_path(dst).read_text(encoding="utf-8"))
        self.assertEqual(json.loads(result.stdout)["fx"], meta["fx"])
        self.assertEqual(meta["pcm"]["peak_dbfs"], -3)
        with self.assertRaises(FileExistsError):
            assets.preflight(dst, False)
        with self.assertRaises(ValueError):
            assets.preflight(src, True, [src])

    def test_showcase(self):
        audio, index = assets.pack(showcase.sounds())
        self.assertEqual(len(index["clips"]), 12)
        self.assertIn("parry", index["clips"])
        self.assertLess(dsp.stats(audio)["peak_dbfs"], -2)

    def test_preset_introspection_needs_no_dependencies(self):
        tool = Path(__file__).parent.resolve()
        def describe(*args):
            output = subprocess.check_output([sys.executable, "-S", str(tool), "mix", "laser",
                                              "--describe", *args])
            return json.loads(output)
        default = describe()
        tuned = describe("--gain", "sub=3", "--charge-ms", "800")
        self.assertEqual(default["markers_ms"]["blast"], 1600)
        self.assertEqual(tuned["layers"]["sub"]["gain_db"], default["layers"]["sub"]["gain_db"]+3)
        for name in ("arc", "sub", "beam", "echo"):
            self.assertEqual(default["layers"][name]["at_ms"]-tuned["layers"][name]["at_ms"], 800)
        self.assertEqual(default, describe())

    def test_short_preset_packs_both_cues_in_one_run(self):
        tool = Path(__file__).parent.resolve()
        bank = self.root/"weapon.wav"
        result = subprocess.check_output([sys.executable, str(tool), "mix", "laser",
                                          "--charge-ms", "800", "--gain", "sub=3", "--bank", str(bank)])
        index = json.loads(result)
        self.assertEqual(index["clips"]["charge"][1], dsp.frames(800))
        start, length = index["clips"]["blast"]
        samples = wavfile.read(bank)[1]
        self.assertLess(np.flatnonzero(np.abs(samples[start:start+length]) > 300)[0], dsp.frames(1))
        self.assertNotIn("recipe", index)
        self.assertEqual(len(list(self.root.iterdir())), 2)

    def test_solo_mute_gain_and_envelope_use_local_time(self):
        wavfile.write(self.root/"tap.wav", dsp.RATE, self.tick.astype(np.float32))
        recipe = {"layers": [
            {"name": "core", "file": "tap.wav"},
            {"name": "tail", "file": "tap.wav", "at": 20, "gain_db": -3,
             "envelope": [[0, -12], [20, 0]]}
        ]}
        tail = assets.render(recipe, self.root, solo=["tail"])
        self.assertAlmostEqual(tail[1323], .5*dsp.db(-9))
        np.testing.assert_array_equal(tail, assets.render(recipe, self.root, mute=["core"]))
        recipe["layers"][0]["file"] = "missing.wav"
        np.testing.assert_array_equal(tail, assets.render(recipe, self.root, solo=["tail"]))
        with self.assertRaisesRegex(ValueError, "Unknown layers"):
            assets.render(recipe, self.root, solo=["typo"])

    def test_invalid_names_offsets_and_envelopes(self):
        for names in [["../outside"], ["a", "A"], ["CON"], ["a/b"]]:
            with self.assertRaises(ValueError):
                recipes.valid_names(names)
        for markers in [{}, {"a": 1}, {"a": 0, "b": .001}, {"a": 0, "b": 10}]:
            with self.assertRaises(ValueError):
                assets.sections(markers, 441)
        with self.assertRaises(ValueError):
            dsp.envelope(self.tick, [[20, 0], [10, -5]])

    def test_laser_stems_rebuild_premaster_and_split_is_exact(self):
        tool = Path(__file__).parent.resolve()
        stems, split = self.root/"stems", self.root/"split"
        target = self.root/"laser.wav"
        result = subprocess.run([sys.executable, str(tool), "mix", str(tool/"laser.json"),
                                 "--stems", str(stems), "--split", str(split), "-o", str(target)],
                                capture_output=True, text=True, check=True)
        info = json.loads(result.stdout)
        self.assertEqual(len(info["tracks"]), 20)
        charge, blast = (wavfile.read(split/name)[1] for name in ("charge.wav", "blast.wav"))
        self.assertEqual(len(charge), dsp.frames(1600))
        self.assertLess(np.flatnonzero(np.abs(blast) > 300)[0], dsp.frames(1))
        np.testing.assert_array_equal(wavfile.read(target)[1], np.r_[charge, blast])
        parts = [dsp.read(stems/(name+".wav")) for name in info["tracks"]]
        rebuilt = dsp.apply(sum(parts), info["recipe"]["fx"])
        np.testing.assert_allclose(dsp.read(target), rebuilt, atol=2e-5)

    def test_stem_conflict_protects_existing_files(self):
        target = self.root/"tap.wav"
        wavfile.write(target, dsp.RATE, self.tick)
        with self.assertRaisesRegex(ValueError, "overwrite input"):
            assets.export_parts(self.tick,
                                {"a": (0, self.tick), "tap": (0, self.tick)}, None,
                                stem_dir=self.root, split_dir=None, force=True, inputs=[target])
        self.assertFalse((self.root/"a.wav").exists())
        np.testing.assert_array_equal(dsp.read(target), self.tick)

    @unittest.skipUnless(os.environ.get("SUSUKI_FIELD_EXE"), "set SUSUKI_FIELD_EXE for GPU test")
    def test_only_parry_changes_on_the_logged_frame(self):
        source = showcase.ROOT/"parry.wav"
        cue = dsp.apply(dsp.read(source), ["trim", "pitch=-3", "fade=1,20", "peak=-3"])
        bank = self.root/"duel.ogg"
        assets.save(bank, *assets.pack([("parry", cue)]))
        env = os.environ.copy()
        env.pop("SUSUKI_FOLEY", None)

        def capture(name):
            output = self.root/name
            result = subprocess.run([env["SUSUKI_FIELD_EXE"], "--bench", "--scene", "fight-test",
                                     "--wav", str(output)], env=env, text=True, capture_output=True,
                                    check=True, errors="replace")
            mark = re.search(r"frame (\d+): the guard turns the blow aside", result.stdout)
            self.assertIsNotNone(mark)
            rate, audio = wavfile.read(output)
            self.assertEqual(rate, dsp.RATE)
            return int(mark.group(1)), audio.astype(float)

        frame, original = capture("original.wav")
        env["SUSUKI_FOLEY"] = str(bank)
        changed_frame, changed = capture("edited.wav")
        self.assertEqual(frame, changed_frame)
        difference = np.max(np.abs(changed-original), axis=1)
        audible = np.flatnonzero(difference > .01*difference.max())
        self.assertTrue(audible.size)
        # Field reports one-based 60 Hz frame numbers.
        self.assertEqual(1 + audible[0] // (dsp.RATE//60), frame)


if __name__ == "__main__":
    unittest.main()
