# Requirements for a custom recovery

A recovery is built for one model and sometimes for one version of Android. If any of these points fails, do not install it.

- The project lists your exact model, such as `SM-S918B`, and not only the commercial name.
- The bootloader can be unlocked and you already unlocked it.
- The recovery supports the version of Android you have.
- The project documents the installation for your model.
- You have the complete official firmware saved, in case you need to go back.

## How Rustodin helps

- The analysis shows whether an image carries Samsung's signature block.
- With a locked bootloader, an unsigned image is reported as incompatible.
- With an unknown lock state, the result is not verified.

See [what unlocking requires](unlock-requirements.md).
