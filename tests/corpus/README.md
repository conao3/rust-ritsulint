# Reduced corpus

`laws.tar.xz` holds, for each law listed in `../corpus-expected.txt` and `../corpus-rejected.txt`, the XML of the revision in force on 2026-11-17, as `<revision id>/<revision id>.xml`. `make corpus-check-reduced` runs `make corpus-check` over it. The files are fixed here because e-Gov corrects the text of a revision without changing its ID.

`make reduced-corpus CORPUS=path/to/xml` writes the archive from the e-Gov bulk download.

Source: e-Gov 法令検索 (<https://laws.e-gov.go.jp/>), under the [Public Data License 1.0](https://www.digital.go.jp/resources/open_data/public_data_license_v1.0). The XML files are as e-Gov gives them. The selection and the archive are by the ritsulint project. The Apache-2.0 license of this repository does not cover them.
