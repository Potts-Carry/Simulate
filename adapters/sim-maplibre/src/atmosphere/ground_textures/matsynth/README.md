# Soil and grass from Matsynth

`tools.wgsl` and `earth.wgsl` are unmodified copies from
[Matsynth](https://github.com/xirtus/Matsynth), commit
`43de6b6ff9ce85756360b4a750c2d28e41ec39f0`. They are under the Mozilla Public
License 2.0 (`LICENSE-MPL-2.0`), unlike the rest of the repository. Changes to
these two files stay under that licence.

`../bake.wgsl` calls them once, when the graphics start, to draw the ground
textures. No image files are used.
