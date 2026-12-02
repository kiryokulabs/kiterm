# Embedded font

`HackNerdFontMono-Regular.ttf`: Hack 3.003 patched by Nerd Fonts 3.4.0,
unchanged from the installed upstream font. Embedded in the renderer so a
standalone Kiterm executable has Powerlevel10k/Powerline icons without requiring
system-wide font installation. A configured installed font remains first choice;
Hack Nerd Font Mono supplies missing glyphs or the whole font if unavailable.

Original font copyright and MIT/Bitstream license are preserved in the font's
name table and reproduced in `LICENSE-Hack.txt` (extracted from that table).

Upstream sources and licensing:
- https://github.com/ryanoasis/nerd-fonts/tree/v3.4.0/patched-fonts/Hack
- https://github.com/source-foundry/Hack/blob/master/LICENSE.md
- https://github.com/ryanoasis/nerd-fonts/blob/v3.4.0/LICENSE
- https://github.com/ryanoasis/nerd-fonts/blob/v3.4.0/license-audit.md

No font files or executables are downloaded automatically at runtime.

## Combining marks fallback

KitermMarks.ttf is a 46 KiB, marks-only subset of the installed upstream
IosevkaTerm NF Regular (Nerd Fonts). It covers combining marks only, not letters,
icons or emoji. It is embedded last in the terminal fallback list, without
changing the configured font's priority. License/copyright are preserved in
LICENSE-KitermMarks.txt and the font metadata (SIL OFL 1.1). Family/full/PostScript
name records are omitted; the derived font is internally named Kiterm Marks.

Generated once with HarfBuzz 15.1.0; neither HarfBuzz nor a network connection is
required to build or run Kiterm:

    hb-subset IosevkaTermNerdFont-Regular.ttf \
      --unicodes=0300-036F,1AB0-1AFF,1DC0-1DFF,20D0-20FF,FE20-FE2F \
      --name-IDs=0,13,14 --output-file=KitermMarks.ttf

Upstream: https://github.com/be5invis/Iosevka
Nerd Fonts patch: https://github.com/ryanoasis/nerd-fonts

SHA-256:

d5116846a175ef4a988f61241dd3572d6a9dd3e09d4d168c67954b10783a7880  IosevkaTermNerdFont-Regular.ttf (source)
8d477c2c8ff2fcd36c6a6a86ef65342605ef2f49e083422df45a715c139138b0  assets/fonts/KitermMarks.ttf
