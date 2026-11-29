"""Regenerates Pages coverage and the shared app/Rust airport coordinate map.

Run this after adding airports so Pages and Center route guidance stay in
sync with the airport catalog:

    python3 scripts/generate_coverage_data.py
"""
import json
import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA_DIR = os.path.join(ROOT, "crates", "atc-core", "data")
COORDS_PATH = os.path.join(DATA_DIR, "airport_coords.json")

ISO = {
    "Denmark": 208, "Estonia": 233, "Finland": 246, "France": 250, "Germany": 276,
    "Ireland": 372, "Japan": 392, "Latvia": 428, "Lithuania": 440,
    "Norway": 578, "Sweden": 752, "Turkey": 792,
    "United Arab Emirates": 784, "United Kingdom": 826, "United States": 840,
}

# Countries where the catalog covers the notable airport aerodromes used by the
# coverage map. Denmark follows NAVIAIR VFG AD 1.3; Sweden follows LFV AD 1.3's
# runway aerodromes (48 AD 2 + 91 AD 1.1.12; heliports are outside this map).
FULL_COVERAGE = {"Denmark", "Estonia", "Latvia", "Lithuania", "Sweden"}

# Countries deliberately left out, with the reason shown on hover.
EXCLUDED = [
    {
        "name": "Russia", "iso": 643,
        "reason": "Excluded in protest of the full-scale invasion of Ukraine and the "
                   "hybrid war Russia is waging against Lithuania and its neighbors.",
    },
    {
        "name": "North Korea", "iso": 408,
        "reason": "Excluded over the North Korean government's human rights record.",
    },
    {
        "name": "Israel", "iso": 376,
        "reason": "Excluded in protest of the genocide in Gaza.",
    },
]


def main():
    catalog = json.load(open(os.path.join(DATA_DIR, "catalog.json")))
    by_region = {}
    coordinates = json.load(open(COORDS_PATH))
    for a in catalog:
        icao = a["icao"]
        airport = json.load(open(os.path.join(DATA_DIR, f"{icao.lower()}.json")))
        rp = airport.get("reference_point", {})
        if rp.get("lat") is not None and rp.get("lon") is not None:
            coordinates[icao] = [rp["lat"], rp["lon"]]
        by_region.setdefault(a["region"], []).append({
            "icao": icao,
            "name": a["name"],
            "lat": rp.get("lat"),
            "lon": rp.get("lon"),
        })

    countries = []
    for region in sorted(by_region):
        countries.append({
            "name": region,
            "iso": ISO[region],
            "status": "full" if region in FULL_COVERAGE else "partial",
            "airports": sorted(by_region[region], key=lambda a: a["icao"]),
        })

    out = {"countries": countries, "excluded": EXCLUDED}
    out_path = os.path.join(ROOT, "docs", "data", "coverage.json")
    with open(out_path, "w") as f:
        json.dump(out, f, indent=2)
    with open(COORDS_PATH, "w") as f:
        json.dump(coordinates, f, indent=2, sort_keys=True)
    print(f"wrote {out_path}: {len(countries)} countries, "
          f"{sum(len(c['airports']) for c in countries)} airports")
    print(f"updated {COORDS_PATH}: {len(coordinates)} route coordinates")


if __name__ == "__main__":
    main()
