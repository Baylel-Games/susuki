"""Optional, development-only sound generators. Import model runtimes on demand."""
import hashlib
import json
import os
import tempfile
from pathlib import Path

import numpy as np


POCKET_LANGUAGE = "english_7m_2026-10"
TINY_REPO = "junxiliu/TinyAudio"
TINY_REVISION = "28e4c990d18044131e77e8528d5d79c3e7714891"


class TinyAudio:
    """One-step CPU inference using the public TinyAudio-MF ONNX graph interface."""

    def __init__(self, directory=None):
        try:
            import onnxruntime as ort
            from tokenizers import Tokenizer
        except ImportError as exc:
            raise RuntimeError("Install tools/foley/requirements-tiny.txt for generate") from exc
        self.info = {"model": TINY_REPO, "revision": TINY_REVISION} if directory is None else {
            "model": "tinyaudio_mf", "model_dir": str(directory)}
        if directory is None:
            from huggingface_hub import snapshot_download
            root = snapshot_download(TINY_REPO, revision=TINY_REVISION,
                                     allow_patterns=["cpu/standard/*"])
            directory = Path(root) / "cpu/standard"
        directory = Path(directory)
        meta = json.loads((directory / "pipeline.json").read_text(encoding="utf-8"))
        if meta["model"] != "tinyaudio_mf" or meta["audio_sample_rate"] != 44100:
            raise ValueError("Expected the TinyAudio-MF 44.1 kHz CPU export")
        self.shape = (1, meta["latent_seq_len"], meta["latent_dim"])
        self.length = meta["prompt_max_length"]
        self.tokenizer = Tokenizer.from_file(str(directory / meta["tokenizer_dir"] / "tokenizer.json"))
        self.tokenizer.no_padding()
        self.tokenizer.no_truncation()
        options = ort.SessionOptions()
        options.intra_op_num_threads = 4

        def session(name):
            return ort.InferenceSession(str(directory / meta["artifacts"][name]), options,
                                        providers=["CPUExecutionProvider"])

        self.encode = session("text_encoder")
        self.step = session("meanflow_step")
        self.decode = session("vae_decode")

    def render(self, text, seed):
        tokens = self.tokenizer.encode(text).ids
        if len(tokens) > self.length:
            raise ValueError(f"Shorten prompt to {self.length} tokens including special tokens")
        ids = np.full((1, self.length), self.tokenizer.token_to_id("<|padding|>"), dtype=np.int64)
        ids[0, :len(tokens)] = tokens
        mask = np.zeros_like(ids)
        mask[0, :len(tokens)] = 1
        hidden, padding = self.encode.run(["text_hidden", "text_padding_mask"],
                                          {"input_ids": ids, "attention_mask": mask})
        noise = np.random.default_rng(seed).standard_normal(self.shape, dtype=np.float32)
        params = dict(t=1, r=0, cfg_strength=7, cfg_interval_min=0, cfg_interval_max=1)
        inputs = {k: np.array([v], dtype=np.float32) for k, v in params.items()}
        inputs.update(x=noise, text_hidden=hidden, text_padding_mask=padding.astype(bool))
        latent, = self.step.run(["x_next"], inputs)
        audio, = self.decode.run(["audio"], {"x": latent})
        return 44100, audio.reshape(-1)


class Pocket:
    """Use a built-in English speaker, with the same model loaded for all takes."""

    def __init__(self, voice):
        if not voice.isidentifier():
            raise ValueError("Choose a built-in Pocket TTS voice, e.g. alba")
        try:
            import torch
            from pocket_tts import TTSModel
            from importlib.metadata import version
        except ImportError as exc:
            raise RuntimeError("Install pocket-tts>=4.0.1,<5 for speak") from exc
        language = POCKET_LANGUAGE
        self.info = {"model": language, "voice": voice, "pocket_tts": version("pocket-tts")}
        self.torch = torch
        self.model = TTSModel.load_model(language=language)
        self.voice = self.model.get_state_for_audio_prompt(voice)

    def render(self, text, seed):
        self.torch.manual_seed(seed)
        audio = self.model.generate_audio(self.voice, text)
        return self.model.sample_rate, audio.cpu().numpy().reshape(-1)


class LayerCache:
    """Reuse dry takes across edits. A cache hit needs neither model packages nor network."""

    def __init__(self, directory):
        self.directory = Path(directory)
        self.models = {}
        self.hits = 0
        self.renders = 0

    def get(self, kind, text, seed=7, voice=None):
        if __package__:
            from . import dsp
        else:
            import dsp
        from scipy.io import wavfile

        if kind not in ("tiny", "speech") or not text.strip() or not 0 <= seed < 2**63:
            raise ValueError("Expected tiny or speech, non-empty text and a nonnegative seed")
        if kind == "tiny" and voice is not None:
            raise ValueError("Only speech has a voice")
        if kind == "speech":
            voice = voice or "alba"
        model_id = TINY_REVISION if kind == "tiny" else POCKET_LANGUAGE
        key = json.dumps([1, model_id, text, seed, voice], allow_nan=False).encode()
        target = self.directory / (hashlib.sha256(key).hexdigest()+".wav")
        if target.is_file():
            self.hits += 1
            return dsp.read(target)
        if (kind, voice) not in self.models:
            self.models[kind, voice] = TinyAudio() if kind == "tiny" else Pocket(voice)
        rate, samples = self.models[kind, voice].render(text, seed)
        dry = dsp.mono(rate, samples).astype(np.float32)
        self.directory.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=self.directory) as tmp:
            wavfile.write(Path(tmp)/target.name, dsp.RATE, dry)
            os.replace(Path(tmp)/target.name, target)
        self.renders += 1
        return dry.astype(np.float64)
