#!/usr/bin/env python3
"""Arrange the factory song presets (assets/songs.json) from the groove library.

Every song is made of library grooves: an intro, verses and choruses with a
fill into each new section, a bridge, and an ending. Blues and jazz songs are
played as 12-bar choruses instead. Section lengths are scaled so each song
runs about three minutes at its style's tempo.

    python3 scripts/make_songs.py        rewrites assets/songs.json
"""
import json
from collections import OrderedDict, defaultdict
from pathlib import Path

root = Path(__file__).resolve().parents[1]
library = json.loads((root / 'assets' / 'library.json').read_text())

# Genres in browser order; odd-meter styles are listed as Progressive.
GENRES = ['Rock', 'Blues', 'Jazz', 'Progressive', 'Metal', 'Funk', 'Soul', 'Pop',
          'Hip-Hop', 'Electronic', 'World', 'Country']
GENRE_OF = {'Odd meter': 'Progressive'}
TWELVE_BAR = {'Blues Shuffle', 'Texas Shuffle', 'Slow Blues', 'Jazz Swing', 'Bebop'}
TARGET_SECONDS = 190

# Song titles per style. A style with two titles gets a second song, played
# on different patterns of the same style.
TITLES = {
    'Studio Rock': ['Daybreak Highway', 'Amber Signal'],
    'Hard Rock': ['Iron Sunrise', 'Burning Horizon'],
    'Alternative Rock': ['Paper Lanterns'],
    'Indie Rock': ['Corner Shop Static'],
    'Pop Punk': ['Last Bus Home'],
    'Punk': ['Three Chords at Dawn'],
    'Slow Blues': ['Midnight Before Morning', 'Low Lamp Blues'],
    'Blues Shuffle': ['Rooster Shuffle', 'Porch Light Boogie'],
    'Texas Shuffle': ['Dust Devil Strut'],
    'Jazz Swing': ['Blue Hour Swing', 'Late Set at the Copper Room'],
    'Bebop': ['Quick Silver Changes'],
    'Jazz Waltz': ['Waltz for First Light'],
    'Progressive 7/8': ['Seven Suns', 'Clockwork Tide'],
    'Progressive 5/4': ['Five Gates of Morning', 'Odd Hours'],
    'Odd 5/8': ['Hummingbird Engine'],
    'Odd 9/8': ['Nine Lanterns'],
    'Odd 11/8': ['Eleven Steps to the Sea'],
    'Heavy Metal': ['Forge of the Dawn'],
    'Thrash': ['Shrapnel Sky'],
    'Metalcore': ['Breaking Daylight'],
    'Djent': ['Polymeter Machine'],
    'Doom': ['Slow Eclipse'],
    'Blast Beats': ['Black Sun Storm'],
    'Funk': ['Sunup Strut'],
    'Linear Funk': ['Straight Line Groove'],
    'Afrobeat': ['Lagos Morning'],
    'Soul': ['Sweet Early Light'],
    'Motown': ['Dancing on the Corner'],
    'R&B': ['Velvet Morning'],
    'Neo-Soul': ['Honey and Smoke'],
    'Pop': ['Golden Hour'],
    'Ballad': ['Lanterns in the Rain'],
    'Hip-Hop': ['City Wakes Up'],
    'Boom Bap': ['Dusty Crates'],
    'Trap Kit': ['Neon Rooftops'],
    'Disco': ['Mirrorball Sunrise'],
    'House Kit': ['Four to the Dawn'],
    'Drum & Bass': ['Night Train Rush'],
    'Breakbeat': ['Broken Daylight'],
    'Reggae': ['Island Daybreak'],
    'One Drop': ['Easy Tide'],
    'Ska': ['Upstroke Sunrise'],
    'Bossa Nova': ['Ipanema Mist'],
    'Samba': ['Carnival Dawn'],
    'Baiao': ['Sertao Road'],
    'Songo': ['Havana Light'],
    'Cascara': ['Salsa at Sunrise'],
    'Afro-Cuban 6/8': ['Bembe at First Light'],
    'Country Rock': ['Two Lane Morning'],
    'Country Train': ['Freight Line Sunrise'],
}

# Index the library: style -> pattern family -> section -> groove, plus the
# style's fills (family -> length -> groove), intros and endings.
grooves = defaultdict(lambda: OrderedDict())
fills = defaultdict(lambda: OrderedDict())
intros, endings, info = defaultdict(dict), defaultdict(dict), {}
for g in library['grooves']:
    style, parts = g.get('style'), g['name'].split(' · ')
    if not style or not g['id'].startswith('ir-') or len(parts) < 2:
        continue
    info.setdefault(style, g)
    kind = g.get('kind')
    if kind == 'Groove' and len(parts) == 3:
        grooves[style].setdefault(parts[1], {})[g.get('section')] = g
    elif kind == 'Fill' and len(parts) == 3:
        fills[style].setdefault(parts[1], {})[parts[2]] = g
    elif kind == 'Intro':
        intros[style][parts[-1]] = g
    elif kind == 'Ending':
        endings[style][parts[-1]] = g


def steps(g):
    n, d = (int(x) for x in g['signature'].split('/'))
    return n * 16 // d * g['bars']


def arrange(style, take):
    """The sections of one song in `style`; `take` picks other patterns for
    a second song."""
    families = list(grooves[style].values())
    fill_families = list(fills[style].values())

    def part(i, *sections):
        family = families[i % len(families)]
        for s in sections:
            if s in family:
                return family[s]
        return next(iter(family.values()))

    def fill(i, length):
        family = fill_families[(i + take) % len(fill_families)]
        return family.get(length) or next(iter(family.values()))

    verse = part(take * 2, 'Verse')
    ghosts = part(take * 2, 'Ghost notes', 'Verse')
    chorus = part(take * 2 + 5, 'Chorus', 'Verse')
    bridge = part(take * 2 + 2, 'Verse', 'Chorus')
    solo = part(take * 2 + 7, 'Chorus', 'Verse')
    intro = intros[style].get('Count-in pickup') or fill(1, '1 bar')
    ending = (endings[style].get('Final hit') or endings[style].get('Stop-time ending')
              or fill(0, '2 bars'))

    def sections(k):
        if style in TWELVE_BAR:
            # 12-bar choruses: five 2-bar grooves and a 2-bar fill each, the
            # head on the verse groove, solos on the chorus grooves.
            chorus_groove = [('Head', verse), ('Head', ghosts)] + \
                [('Solo', solo if c % 2 else chorus) for c in range(k)] + [('Head out', verse)]
            out = [('Intro', intro, 1)]
            for c, (label, g) in enumerate(chorus_groove):
                # Ten bars of groove: a 4-bar groove twice, then a 2-bar one.
                out.append((label, g, 10 // g['bars']))
                if 10 % g['bars']:
                    out.append((label, ghosts, (10 % g['bars']) // ghosts['bars']))
                out.append(('Turnaround', fill(c, '1 beat' if c % 2 == 0 else '2 beats'), 1))
            # A two-bar ending closes the last chorus on bar 12.
            out[-1] = ('Ending', endings[style].get('Stop-time ending') or ending, 1)
            return out
        return [
            ('Intro', intro, 1),
            ('Verse', verse, 3 * k), ('Fill', fill(0, '1 beat'), 1),
            ('Chorus', chorus, 2 * k), ('Fill', fill(1, '2 beats'), 1),
            ('Verse 2', ghosts, 3 * k), ('Fill', fill(2, '1 beat'), 1),
            ('Chorus', chorus, 2 * k), ('Fill', fill(3, '1 bar'), 1),
            ('Bridge', bridge, 2 * k), ('Fill', fill(1, '2 bars'), 1),
            ('Chorus', chorus, 2 * k), ('Fill', fill(0, '2 beats'), 1),
            ('Outro', chorus, k),
            ('Ending', ending, 1),
        ]

    bpm = info[style].get('bpm') or 120

    def seconds(s):
        return sum(steps(g) * r for _, g, r in s) * 15 / bpm

    # The length scale whose song lands nearest the target.
    best = min(range(1, 9), key=lambda k: abs(seconds(sections(k)) - TARGET_SECONDS))
    return bpm, sections(best)


songs = []
for genre in GENRES:
    for style, titles in TITLES.items():
        family = info[style].get('family', '')
        if GENRE_OF.get(family, family) != genre:
            continue
        for take, title in enumerate(titles):
            bpm, sections = arrange(style, take)
            # Name each fill after the section it leads into.
            sections = [(f'{label} into {sections[i + 1][0]}'
                         if label in ('Fill', 'Turnaround') and i + 1 < len(sections) else label, g, r)
                        for i, (label, g, r) in enumerate(sections)]
            # Merge back-to-back runs of the same groove into one section.
            merged = []
            for label, g, repeats in sections:
                if merged and merged[-1]['groove'] == g['id']:
                    merged[-1]['repeats'] += repeats
                else:
                    merged.append({'label': label, 'groove': g['id'], 'repeats': repeats})
            songs.append({'name': title, 'genre': genre, 'style': style, 'bpm': bpm,
                          'sections': merged})

missing = set(TITLES) - {s['style'] for s in songs}
if missing:
    raise SystemExit(f'no genre for {sorted(missing)}')
out = root / 'assets' / 'songs.json'
out.write_text(json.dumps({'songs': songs}, indent=1) + '\n')
print(f'{len(songs)} songs -> {out}')
