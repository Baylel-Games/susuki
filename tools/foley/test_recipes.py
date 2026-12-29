"""One-off sounds, timeline edits, and offline generation cache behavior."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import numpy as np
from scipy.io import wavfile

import assets
import dsp
import recipes
import sources


TOOL = Path(__file__).parent.resolve()


class Composition(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def cli(self, *args, stdin=None, bare=False):
        result = subprocess.run([sys.executable, *(["-S"] if bare else []), str(TOOL), "mix", *args],
                                input=stdin, cwd=self.root, text=True, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        return [json.loads(line) for line in result.stdout.splitlines()]

    def test_from_scratch_with_anchored_wav_and_portable_save(self):
        pulse = np.zeros(4000, dtype=np.int16)
        pulse[3] = 22000
        wavfile.write(self.root/"click here.wav", dsp.RATE, pulse)
        bank, preview, saved = self.cli(
            "--marker", "pull=0", "--marker", "release=500",
            "--layer", "cable", "noise", "ms=480", "lowpass=800", "db=-12",
            "--layer", "snap", "wav", "click here.wav", "at=release+5",
            "--layer", "body", "sine", "hz=165:48", "at=release+17", "ms=180",
            "--duration", "pull=350", "--save", "session/mix.json",
            "--bank", "bank.wav", "-o", "preview.wav")
        self.assertEqual(saved["layers"], 3)
        self.assertEqual(bank["clips"]["pull"][1], dsp.frames(350))
        self.assertEqual(preview["tracks"]["snap"]["start_frame"], dsp.frames(355))
        self.assertEqual(preview["tracks"]["body"]["frames"], dsp.frames(180))
        self.assertEqual(preview["tracks"]["cable"]["frames"], dsp.frames(336))
        self.cli("session/mix.json", "-o", "replay.wav")
        self.assertEqual((self.root/"preview.wav").read_bytes(), (self.root/"replay.wav").read_bytes())

    def test_stdin_describe_and_save_without_dsp_packages(self):
        payload = json.dumps({"layers": [{"name": "hum", "synth": {"kind":"sine", "ms":70}}]})
        report, = self.cli("-", "--layer", "door", "tiny", "A large door closing.",
                           "at=45", "ms=600", "--describe", stdin=payload, bare=True)
        self.assertEqual(report["layers"]["door"]["source"], "tiny")
        self.assertEqual(report["layers"]["door"]["at_ms"], 45)
        self.cli("--layer", "warning", "speech", "Go!", "--save", "voice.json", bare=True)
        self.assertEqual(len(list(self.root.iterdir())), 1)

    def test_one_cue_bank_and_default_headroom(self):
        result, = self.cli("--layer", "pop", "fm", "hz=810:75", "ms=140",
                           "--layer", "click", "noise", "ms=9", "--bank", "spark.wav")
        self.assertEqual(list(result["clips"]), ["spark"])
        self.assertEqual(result["pcm"]["peak_dbfs"], -2)
        self.assertNotIn("recipe", result)

    def test_optional_models_are_lazy_and_cache_only_unprocessed_samples(self):
        spec = recipes.inline(["stone", "tiny", "A rock drops", "seed=14"], self.root)
        recipe = {"layers": [spec]}
        cache = self.root/"cache"
        with patch.object(sources, "TinyAudio") as model:
            model.return_value.render.return_value = (44100, np.linspace(0, .4, 500))
            a = assets.render(recipe, cache=sources.LayerCache(cache))
            spec["gain_db"] = -6
            b = assets.render(recipe, cache=sources.LayerCache(cache))
            self.assertEqual(model.call_count, 1)
            np.testing.assert_allclose(b, a*dsp.db(-6))
            spec["generate"]["seed"] += 1
            assets.render(recipe, cache=sources.LayerCache(cache))
            self.assertEqual(model.call_count, 2)
            spec["generate"]["text"] = "Another sound"
            layer = recipes.inline(["air", "noise", "ms=80"], self.root)
            recipe["layers"].append(layer)
            assets.render(recipe, solo=["air"], cache=sources.LayerCache(cache))
            layer["fx"] = ["unknown=56"]
            with self.assertRaisesRegex(ValueError, "Unknown effect"):
                assets.render(recipe, cache=sources.LayerCache(cache))
            self.assertEqual(model.call_count, 2)

    def test_bad_controls_and_timeline_fail(self):
        for words in [["bad", "noise", "hz=440"], ["bad", "sine", "ms=nan"],
                      ["bad", "tiny"], ["bad", "fm", "index=nan"], ["bad", "unknown"]]:
            with self.assertRaises(ValueError):
                recipes.inline(words, self.root)
        for markers in [{"zero": 5}, {"zero": 0, "also": 0}, {"zero": 0, "later": -1}]:
            with self.assertRaises(ValueError):
                recipes.timeline(markers)
        with self.assertRaises(ValueError):
            recipes.retime({"markers": {"go": 0}}, "go", 200)


if __name__ == "__main__":
    unittest.main()
