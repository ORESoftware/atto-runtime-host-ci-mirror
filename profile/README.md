# Atto Biology

Atto Biology explores how [AttoLang](https://github.com/atto-lang) actors can adapt their behavior and how simple local rules can produce reproducible simulations. Cells and their interactions are software models.

| Project | What it explores |
| --- | --- |
| [AttoMorph](https://github.com/atto-biology/atto-morph) | How an actor can switch behavior and migrate state while retaining its identity. |
| [AttoCell](https://github.com/atto-biology/atto-cell) | How a cell can specialize in response to the workload it observes. |
| [AttoAutomata](https://github.com/atto-biology/atto-automata) | How finite-state and cellular automata evolve under deterministic local rules. |

The projects have initial native AttoLang guest implementations. The experimental next stage is autonomous workload-driven cells, canonical morph admission, and bounded multigeneration simulation. All new implementation code in this initiative is AttoLang; shell commands are permitted for build and test orchestration. No Python implementations, dependencies, or test harnesses. See the [adaptive cells contract](../docs/adaptive-cells.md).
