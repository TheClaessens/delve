# Cost-Aware Delegation

Every delegation boundary has a budget. Account for delegation overhead itself, and hard-cap scope to prevent work from expanding to fill available resources.

**Why:** Agent turns, CI minutes, and API dollars are finite. Without explicit budgets, work expands to fill the available resources.

**Pattern:**
- **Budget before delegating:** Estimate turns per phase: setup, read context, implement, verify + fix, commit. If total exceeds budget, scope is too large
- **Front-load context to avoid rediscovery costs:** Every piece of analysis withheld is a turn wasted. Cost of a longer prompt is one read; cost of rediscovery is multiple turns
- **Hard-cap scope:** Limit files per phase. One function/type + tests per unit of work. Without caps, work expands
- **Account for coordination overhead:** Team coordination costs turns. Direct task delegation returns results without coordination tax
- **Match the model to the work:** Give mechanical, fully specified work to the cheapest capable model, integration work to a mid-tier one, and keep review with the lead. Batch consecutive phases that edit the same files into one run
- **Fix shared names up front:** When later runs build on earlier ones, put type and function names in the first brief, so each run starts from a known interface. Two can then work in one folder at once: one changes existing files, and the other writes new modules that stay unregistered until the first is done, so they cannot break its build
- **Merge parallel work before calling it done:** Branches that pass alone can still clash or leave gaps between them. Combine them locally, run every check on the result and look at it. Merge in order of dependency, and compile after each merge. Then give the whole to one fresh reviewer who looks only for faults between the parts and has to reproduce each one: that finds what the tests of every part miss
- **Plan only the review you will run:** A step such as a fresh reviewer written into a phase is easy to drop when the change turns out small. Decide when the change is known, and say in the report which one happened
- **Exit smart, not late:** Commit passing work before your budget runs out, not at the last moment
