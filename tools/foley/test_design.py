"""Regression tests for the procedural sources and in-process Foley workflow."""
import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import numpy as np
from scipy.io import wavfile

from tools.foley import assets, dsp, sources
from tools.foley.design import audition, layer, render, variations


TOOL = Path(__file__).parent.resolve()


class Acoustics(unittest.TestCase):
    def test_seed_length_edges_and_headroom(self):
        for kind in ("impact", "string", "texture"):
            with self.subTest(kind=kind):
                x = dsp.synth(kind, 360, 221, seed=13)
                self.assertEqual(len(x), dsp.frames(360))
                self.assertEqual((x[0], x[-1]), (0, 0))
                self.assertEqual(dsp.stats(x)["peak_dbfs"], -1)
                np.testing.assert_array_equal(x, dsp.synth(kind, 360, 221, seed=13))
                self.assertFalse(np.array_equal(x, dsp.synth(kind, 360, 221, seed=14)))

    def test_fundamental_and_damping(self):
        def power(x):
            return np.abs(np.fft.rfft(x, n=dsp.RATE))**2

        string = dsp.synth("string", 480, 200, position=.5, stiffness=0)
        self.assertAlmostEqual(np.argmax(power(string)), 200, delta=1)
        self.assertLess(power(string)[400], power(string)[200]*.001)
        soft = dsp.synth("impact", 550, 313, modes=[1, 4], damping=0, hardness=.95)
        damped = dsp.synth("impact", 550, 313, modes=[1, 4], damping=.8, hardness=.95)
        self.assertGreater(power(soft)[1252], power(soft)[1000]*100)
        self.assertLess(np.linalg.norm(damped[10000:]), np.linalg.norm(soft[10000:])*.6)

    def test_body_keeps_attack_and_adds_tail(self):
        x = np.zeros(230)
        x[100] = 1
        y = dsp.apply(x, ["resonate=350,240,0.5"])
        self.assertEqual(len(y), len(x)+dsp.frames(240)-1)
        self.assertAlmostEqual(y[100], .5)
        self.assertGreater(np.linalg.norm(y[len(x):]), .1)
        self.assertLess(np.linalg.norm(y[-200:]), .001)

    def test_bad_controls(self):
        for kind, opts in [("string", {"position": 0}), ("impact", {"modes": []}),
                           ("impact", {"hz": (480, 340)}), ("texture", {"density": 1e5}),
                           ("texture", {"grain": 0}), ("string", {"hardnes": .5})]:
            with self.subTest(kind=kind, opts=opts), self.assertRaises(ValueError):
                layer("bad", kind, **opts)
        with self.assertRaisesRegex(ValueError, "modes"):
            dsp.synth("impact", 200, 15000, modes=[2, 4])


class Design(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.recipe = {"layers": [
            layer("lock", "impact", hz=900, ms=36, modes=[1, 2.8], db=-5),
            layer("cord", "string", hz=(195, 171), ms=300, at="fire+5"),
            layer("air", "texture", hz=(2100, 600), ms=240, at="fire+8", db=-8)
        ], "markers": {"load": 0, "fire": 90}, "fx": ["peak=-3"]}

    def test_variants_keep_reference_and_independent_random_streams(self):
        original = copy.deepcopy(self.recipe)
        a = variations(original, 3, seed=15, only=["cord", "air"])
        self.assertEqual(original, self.recipe)
        self.assertEqual(a["take-01"], original)
        self.assertEqual(a, variations(original, 3, seed=15, only=["cord", "air"]))
        second = a["take-02"]["layers"]
        self.assertEqual(second[0], original["layers"][0])
        self.assertEqual(second[1]["at"], "fire+5")
        self.assertNotEqual(second[1]["synth"]["seed"], original["layers"][1]["synth"]["seed"])
        self.assertAlmostEqual(second[1]["synth"]["start_hz"]/195, second[2]["synth"]["start_hz"]/2100)
        original["layers"].reverse()
        self.assertEqual(second[1], variations(original, 2, seed=15)["take-02"]["layers"][1])
        a["take-02"]["layers"][0]["fx"].append("reverse")
        self.assertEqual(a["take-01"], self.recipe)
        with self.assertRaises(ValueError):
            variations(original, 2, only="typo")

    def test_match_only_preview_and_preserve_bank_and_markers(self):
        quiet = copy.deepcopy(self.recipe)
        quiet["fx"] = ["peak=-15"]
        p = self.root/"session"
        stats = audition({"loud": self.recipe, "quiet": quiet}, p, bank="wav", gap_ms=100)
        x = dsp.read(p/"preview.wav")
        n = stats["loud"]["frames"]
        self.assertEqual(stats["quiet"]["start_frame"], n+dsp.frames(100))
        self.assertFalse(x[n:-n].any())
        np.testing.assert_array_equal(x[:n], x[-n:])
        self.assertAlmostEqual(dsp.stats(x)["peak_dbfs"], -2, places=2)
        bank = dsp.read(p/"bank.wav")
        clips = json.loads((p/"bank.wav.json").read_text())["clips"]
        for name, recipe in [("quiet", quiet), ("loud", self.recipe)]:
            master = wavfile.read(p/"masters"/f"{name}.wav")[1]
            np.testing.assert_array_equal(dsp.pcm(render(recipe)), master)
            a, count = clips[name+"-fire"]
            self.assertEqual(count, n-dsp.frames(90))
            np.testing.assert_array_equal(dsp.pcm(bank[a:a+count]), master[-count:])
        self.assertNotIn("layers", (p/"bank.wav.json").read_text())
        with self.assertRaises(FileExistsError):
            audition({"loud": quiet}, p)

    def test_warn_about_hard_cuts_without_changing_timing(self):
        recipe = {"layers": [layer("tone", "sine", hz=125, ms=100, fx="fade=1,5")],
                  "markers": {"first": 0, "last": 50}, "fx": ["peak=-3"]}
        report = audition({"bell": recipe}, self.root/"cuts")
        cuts = report["bell"]["edge_warnings"]
        self.assertEqual([(c["cue"], c["edge"], c["frame"]) for c in cuts],
                         [("bell-first", "end", 2204), ("bell-last", "start", 2205)])
        self.assertEqual(report["bell"]["frames"], 4410)

    def test_cli_replays_saved_mix_with_relative_wav(self):
        wavfile.write(self.root/"tap.wav", dsp.RATE, np.array([0, .2, 0], np.float32))
        self.recipe["layers"].append({"name": "sample", "file": "tap.wav"})
        p = self.root/"a"
        audition({"a": self.recipe}, p, root=self.root)
        subprocess.run([sys.executable, str(TOOL), "mix", "recipes/a.json", "-o", "again.wav"],
                       cwd=p, check=True, capture_output=True)
        self.assertEqual((p/"masters/a.wav").read_bytes(), (p/"again.wav").read_bytes())

    def test_cli_shorten_resonance_before_next_event(self):
        subprocess.run([sys.executable, str(TOOL), "mix", "--marker", "a=0", "--marker", "b=100",
                        "--layer", "one", "impact", "ms=80", "modes=1,2.1,3.8", "resonate=260,140,.4",
                        "--layer", "two", "string", "hz=270:190", "at=b+20", "--duration", "a=50",
                        "-o", "short.wav"], cwd=self.root, check=True, capture_output=True)
        audio = dsp.read(self.root/"short.wav")
        self.assertTrue(audio[:dsp.frames(50)].any())
        self.assertFalse(audio[dsp.frames(50)-1:dsp.frames(70)].any())
        self.assertTrue(audio[dsp.frames(70):].any())

    def test_shared_model_take_and_no_partial_results(self):
        p = self.root/"takes"
        self.recipe["layers"].append(layer("speech", "speech", "Hello", at=20))
        with patch.object(sources, "Pocket") as model:
            model.return_value.render.return_value = (dsp.RATE, np.linspace(0, .25, 1000))
            audition(variations(self.recipe, 3), p, cache=self.root/"cache")
            self.assertEqual(model.return_value.render.call_count, 1)
        with patch.object(assets, "save", side_effect=OSError("disk")):
            with self.assertRaises(OSError):
                audition({"test": self.recipe}, self.root/"fail", cache=self.root/"cache")
        self.assertFalse((self.root/"fail").exists())


if __name__ == "__main__":
    unittest.main()
