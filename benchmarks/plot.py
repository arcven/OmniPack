"""Plot saved median measurements. Requires matplotlib in a development environment."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def plot(report, output):
    if output.exists():
        raise FileExistsError("Choose a new output file")
    payload = json.loads(report.read_text(encoding="utf-8"))
    rows = payload["medians"]
    profiles = sorted({r["profile"] for r in rows},
                      key=lambda p: (p == "sample-select", p != "store", p))
    groups = [[r for r in rows if r["profile"] == p] for p in profiles]
    sizes = [sum(r["stored_bytes"] for r in group) / 2**20 for group in groups]
    times = [sum(r["total_ns"] for r in group) / 1e9 for group in groups]
    colors = ["#426b35" if p == "sample-select" else "#627482" for p in profiles]
    fig, axes = plt.subplots(1, 2, figsize=(10, 4.6))
    fig.subplots_adjust(left=0.14, right=0.96, top=0.78, bottom=0.2, wspace=0.21)
    fig.text(0.035, 0.93, "OmniBench  /  Six synthetic files", fontsize=17, weight="bold")
    for axis, values, title, label in zip(
        axes, [sizes, times], ["Encoded size", "Verified round-trip time"], ["MiB", "Seconds"]
    ):
        bars = axis.barh(range(len(profiles)), values, color=colors, height=0.55)
        axis.invert_yaxis()
        axis.set_yticks(range(len(profiles)), labels=profiles if axis is axes[0] else [])
        axis.set_title(title, loc="left", fontsize=12, pad=10)
        axis.set_xlabel(label)
        axis.set_xlim(0, max(values) * 1.28)
        axis.bar_label(bars, labels=[f"{value:.2f}" for value in values], padding=4, size=9)
        axis.set_axisbelow(True)
        axis.grid(axis="x", color="#e3e7e2")
        axis.tick_params(axis="both", length=0)
        for spine in axis.spines.values():
            spine.set_visible(False)
    repeats = payload["environment"]["repeats"]
    fig.text(0.035, 0.045, f"In-memory reference harness. Times sum per-file medians "
             f"from {repeats} trials. SHA-256 checked each restored file.", fontsize=9)
    fig.savefig(output, dpi=150, metadata={"Creator": "OmniPack OmniBench"})
    plt.close(fig)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    plot(args.report, args.output)
