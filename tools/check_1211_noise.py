#!/usr/bin/env python3
"""Compare prepared 1.21.11 noise amplitudes and samples with the local vanilla jar.

Requires horizon-worldgen-parity and the extracted server's classpath file.
Reads resources only; the default 26.3 resource bundle is never rewritten.
"""
import argparse
import json
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
ORACLE = "dev.horizonlab.parity.Vanilla1211NoiseOracle"


def f32(bits):
    return struct.unpack(">f", int(bits).to_bytes(4, "big"))[0]


def check(args):
    bundle = json.loads((args.resources / "worldgen/noises.json").read_text(encoding="utf-8"))
    rust_input, java_input, names = [], [], []
    for name, prepared in sorted(bundle.items()):
        namespace, path = name.split(":")
        original = args.resources / "data" / namespace / "worldgen/noise" / (path + ".json")
        raw = json.loads(original.read_text(encoding="utf-8"))
        for seed in (0, 1, -1):
            names.append((name, seed))
            rust_input.append(f"noise {seed} 0 0 {prepared}")
            java_input.append(f"{seed} {json.dumps(raw, separators=(',', ':'))}")
    assert names, "empty noise registry"
    rust = subprocess.run([str(args.probe.resolve())], input="\n".join(rust_input) + "\n",
                          capture_output=True, text=True, check=True, timeout=60).stdout.splitlines()
    # The existing transport includes octave metadata, samples and final RNG state.
    rust_factors = [struct.unpack(">d", int(line.split()[2]).to_bytes(8, "big"))[0]
                    for line in rust if line.startswith("decode ") and line != "decode error"]
    rust_queries = [list(map(f32, line.split()[1:])) for line in rust if line.startswith("query ")]
    assert len(rust_factors) == len(names), "noise decoder rejected a prepared entry"
    classpath = args.classpath_file.read_text(encoding="utf-8").strip()
    with tempfile.TemporaryDirectory(prefix="horizon-1211-noise-") as scratch:
        source = ROOT / "mods/horizon/src/test/java" / (ORACLE.replace(".", "/") + ".java")
        subprocess.run([args.javac, "-J-Xmx64M", "-cp", classpath, "-d", scratch, str(source)],
                       cwd=scratch, check=True, timeout=60)
        java = subprocess.run(
            [args.java, "-Xmx128M", "-XX:+UseSerialGC", "-XX:ActiveProcessorCount=2",
             "-cp", scratch + os.pathsep + classpath, ORACLE],
            cwd=scratch, input="\n".join(java_input) + "\n", capture_output=True,
            text=True, check=True, timeout=60).stdout.splitlines()
    factors = [float(line.split()[1]) for line in java if line.startswith("factor ")]
    queries = [list(map(float, line.split()[1:])) for line in java if line.startswith("query ")]
    assert len(factors) == len(names) and len(queries) == len(rust_queries) == len(names) * 5
    for case, expected, actual in zip(names, factors, rust_factors):
        assert math.isclose(expected, actual, rel_tol=1e-14), f"{case}: factor {actual}, vanilla {expected}"
    worst = 0.0
    for index, (expected, actual) in enumerate(zip(queries, rust_queries)):
        for a, b in zip(expected, actual):
            # 26.3's shared sampler accumulates f32; 1.21.11 accumulates double.
            error = abs(a - b)
            worst = max(worst, error)
            assert error < 2e-6, f"{names[index // 5]}, position {index % 5}: {b}, vanilla {a}"
    print(f"PASS {len(bundle)} noises, {len(names)} seeded instances, "
          f"{len(queries) * 2} samples; max absolute error {worst:.3g}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--resources", type=Path, required=True)
    parser.add_argument("--probe", type=Path, required=True)
    parser.add_argument("--classpath-file", type=Path, required=True)
    parser.add_argument("--java", default=shutil.which("java"))
    parser.add_argument("--javac", default=shutil.which("javac"))
    check(parser.parse_args())


if __name__ == "__main__":
    main()
