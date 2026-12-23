# Names

`names.txt` holds 7,618 names, one per line in lowercase, sorted. It includes every name used at least 2,000 times in US Social Security card applications from 1880 to 2025, counting all years and both sexes together. Each name appears once, however common it is.

- Source: [Baby Names from Social Security Card Applications, National Data](https://catalog.data.gov/dataset/baby-names-from-social-security-card-applications-national-data), published under [CC0](https://creativecommons.org/publicdomain/zero/1.0/).
- Copy used: the Internet Archive's [capture of `names.zip` from 2026-12-17](https://web.archive.org/web/20261217124117id_/https://www.ssa.gov/oact/babynames/names.zip), because ssa.gov refuses command-line downloads. SHA-256 `cd78e975ed7bb358e018dd62fbe14ced89295e9581c49172ca4eedcb011b3724`.

To rebuild the list, run `uv run --no-project data/names/build_list.py path/to/names.zip`.
