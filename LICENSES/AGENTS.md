# LICENSES layout

Root `LICENSE` is this repository’s own MIT license.

Third-party original license texts live at `LICENSES/<owner>/<repo>/LICENSE`.
Keep each file byte-for-byte identical to the upstream source. Never edit
third-party license text in place.

Add or remove a `LICENSES/<owner>/<repo>/` entry only when the matching
upstream code is introduced or removed. When paths change, update every
document that links to them in the same change.

Do not store licenses for crates, tools, or other material that is not
vendored or forked into this repository.
