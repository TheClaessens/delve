# DELVE project direction

- All player-facing copy comes from the creator. Use icons, numbers and visual feedback for prototype interactions. Ask for exact wording if a feature needs text.
- Prioritize playable systems on PC and Mac with Rust and Bevy. Keep art minimal. Use the existing Kenney Tiny Town and Tiny Factory assets for the current prototype.
- The intended loop links exploration, survival and automation. Boss victories should unlock ways to improve factory efficiency or access new resources and gear. Specific encounters, rewards and progression remain open design questions.
- A new game starts with empty hands and nothing on the ground. The first loop runs to a bronze sword: E gathers branches and pebbles; the hands make the axe, pickaxe and crafting bench; the bench makes the furnace, stove and anvil; the furnace turns bronze ore into bars; the anvil makes the sword, which hits nothing yet.
- `C` opens the recipes of the hands anywhere, and E at a bench or anvil opens that station's own list. Crafting is instant and the product pops out. Only processing machines take time. All costs are prototype numbers.
- The pickaxe takes a placed machine back, which is how one is moved.
- Anything the player holds or uses lives in the hotbar. New tools and resources become items there instead of getting their own keys or panels.
- Tools act on what the cursor points at, within reach of the player, and each tool fits its own sources: the axe trees, the pickaxe rocks. Such a source needs several hits and drops its loot on the ground.
- What stands in the world and what the player produced are different things. Mushrooms, branches and pebbles belong to the world and are harvested with E, aimed like a tool. Only loot flies to the player. E also operates machines.
- What lies on the ground flies to a player who comes close. A source gives about one piece for each swing. These numbers, the regrowth of rocks and the pull distance are prototype choices.
- An action needs to feel alive: motion, something that reacts and a sound, not only a changed number.
- Hunger is the first survival stat. Mushrooms feed a little, and a stew from the stove feeds four times as much for one wood. Rates, amounts and walking at half speed while starving are prototype choices. What else starvation should do is an open design question.
- A machine gets a slot for each kind of input, filled ahead and independently, and shows each count. The creator wants to queue resources now and let belts feed any machine later, so do not build recipes that only accept complete sets. A feeder shows a slot only for each kind that waits in it, and no panel while it is empty.
- Many more resources and products will follow, so the creator wants the code to treat them alike. Extend the tables in `src/catalog.rs` before writing code for one kind. See [[codebase/adding-content]].
- A new game has no feeder, belt or mill yet, and nothing uses planks. They stay in the code and the scenarios. A feeder has one belt. One feeder that serves several belts was built and taken out: the creator wants it later, after more thought, as something the player does not have right away. Do not add branching, merging or sorting of belts unasked.
- Any resource can go on a belt. What the machine at the end cannot use falls on the ground beside it and does not stop the belt.
- The number of each machine, what E loads with nothing in hand, production rates and control bindings are prototype choices. The furnace needs no fuel, for simplicity.
