# Managed local package and resources

The authored signed boot fixture's actual Activity consumes package version,
name and label, enabled launcher/provider info, optional metadata, and local
scalar resources. The runtime reads the same bounded, pinned aapt2 reports
already admitted by the signed fixture launcher. Queries never enumerate or
resolve foreign apps, grant permissions, or dispatch intents or providers.
A caller's mutable package/application/metadata object is not authority; fresh
queries return fresh snapshots.

Resource IDs and names are local to the package. Scalar lookup supports
unambiguous strings, booleans, signed/hex integers, canonical AAPT #AARRGGBB
scalar colors and same-type reference chains
of at most 16 hops using default values only. Lookup does not select Android
configurations, decode rich/escaped strings, merge split overlays, or support
drawable, style, array, state-list, themed and framework resource values.
`Resources.getColor(id)` and `getColor(id, null)` consume only local default
color entries; numerically encoded integer resources do not become colors. Unimplemented,
foreign, cyclic, wrong-type and missing values report `Resources.NotFoundException`;
unknown names return 0. The index can name declared unimplemented entries without
claiming their values are usable. Unsupported optional display-only version names
are absent (null); inaccessible labels fail at label lookup, without refusing
otherwise admitted startup. Numeric version identity and startup policy remain strict. Manifest startup policy still uses the
preexisting bounded direct-literal parser, not the expanded runtime alias table.

Run `tools/integrated-boot/run-fixture.sh` in the normal signed authored path
followed by `tools/managed-boot/tests/startup-profile.sh` on the resulting
`synthetic-fixture.apk`. The latter also exercises flags, snapshot mutation,
foreign queries, non-default label, and wrong-type/cyclic reference refusal.
This supports the authored launcher and providers only; it is not a
general Android package manager and not a target APK boot claim.
