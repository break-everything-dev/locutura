# 4. A download that never has to download

**Status:** accepted

**Context.** Networks and voices are 110 MB. Programs like this usually fetch them at the first start.

**Decision.** The archive for players contains everything: Qt, ONNX Runtime, networks, voices, and all licences. `locutura
fetch` remains for those who build it themselves; the archive is filled with it, so files are pinned and checked in
one place.

**Consequences.** Locutura works on a computer that is never online, and will still work when a server is gone. The archive is
larger, and every release carries the same voices again. What lies beside the program is never changed or deleted by it.
