# Final playtest

Back to [[plans/01-hotbar/overview]]

Run `./run.command` and complete one session from a fresh start:

- [ ] E beside a tree does nothing. Pick up the axe and see it in slot 3.
- [ ] Equip every slot by number row, numpad, click and scroll, including wrap-around and empty slots.
- [ ] Harvest with no machines placed. Wood rises by one per tree, at the moment of impact.
- [ ] Stand between two trees and fell each by pointing at it. Clicks on empty ground or a distant tree swing and miss.
- [ ] Click rapidly, and switch slots mid-swing. No extra wood and no stuck animation.
- [ ] Place both machines and connect them. Stray clicks afterward move nothing.
- [ ] Load wood and collect planks. Emptied stacks leave the bar, and new items take the first free slot.
- [ ] Equip the axe and drag a belt from a machine. No swing starts.
- [ ] Drag items to empty and occupied slots. The held item stays held, and releasing outside the bar changes nothing.
- [ ] Resize the window and visit every map edge. The bar stays centered and the player stays visible.

All phases are implemented, and the creator confirmed the build works in play. Automated tests and rendered frames cover the rules and layout. This list is for feel and real input devices. Also repeat [[plans/conveyor-playtest]], since this work changes placement.
