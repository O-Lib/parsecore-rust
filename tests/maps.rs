// MIT License
//
// Copyright (c) 2026-Present O!Lib
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Reading and writing maps.

mod made_up;

use parsecore::{Bank, Beatmap, Break, Curve, Kind, Mode, Node, Path, Point};

fn with_objects(objects: &str) -> Beatmap {
    let text = format!("osu file format v14\n\n[TimingPoints]\n0,300,4,2,0,60,1,0\n\n[HitObjects]\n{objects}");
    Beatmap::from_text(&text)
}

#[test]
fn reads_what_is_in_the_file() {
    let map: Beatmap = made_up::map(0, 50).parse().unwrap();
    assert_eq!((map.format, map.mode, map.objects.len()), (14, Mode::Osu, 50));
    assert_eq!((map.metadata.title.as_str(), map.metadata.background.as_str()), ("Made up", "back.jpg"));
    assert_eq!((map.settings.cs, map.settings.od, map.settings.ar, map.settings.hp), (4.0, 8.3, 9.2, 6.0));
    assert_eq!((map.breaks[0].start, map.breaks[0].end), (9000.0, 11000.0));
    assert_eq!(map.timing.beats.len(), 2);
    assert_eq!(map.timing.speed_at(8000.0).velocity, 1.25);
    assert!(map.timing.effect_at(8000.0).kiai && !map.timing.effect_at(500.0).kiai);
}

#[test]
fn reads_what_only_some_files_have() {
    let map = Beatmap::from_text(
        "osu file format v14\n\n[General]\n// A remark.\nSampleSet: Soft\nSampleVolume: 70\nSpecialStyle: 1\nEpilepsyWarning: 1\n\
         SamplesMatchPlaybackRate: 1\nCountdown: 2\nCountdownOffset: 3 // Another one.\nNobodyKnows: 1\n\n\
         [Editor]\nBookmarks: 100,2000,oops,30000\nNobodyKnows: 1\n\n\
         [Metadata]\nTitle:Made // up\nTitleUnicode:\u{4f5c}\u{308a}\u{7269}\nArtist:Nobody\nArtistUnicode:\u{8ab0}\u{3082}\n\
         Source:A test\nTags:made up\nBeatmapID:4\nBeatmapSetID:44\nNobodyKnows:1\n\n\
         [Difficulty]\nNobodyKnows:1\n\n[Colours]\nSliderBorder : 1,2,3\nSliderBorder : 4,5,6\n\n[Mania]\nNobodyKnows:1",
    );
    let extras = &map.extras;
    assert_eq!((extras.default_bank, extras.default_volume, extras.countdown, extras.countdown_offset), (Bank::Soft, 70, 2, 3));
    assert!(extras.special_style && extras.epilepsy_warning && extras.samples_match_rate);
    assert_eq!(extras.bookmarks, [100, 2000, 30000]);
    let about = &map.metadata;
    assert_eq!((about.title.as_str(), about.title_unicode.as_str()), ("Made // up", "\u{4f5c}\u{308a}\u{7269}"));
    assert_eq!((about.artist.as_str(), about.artist_unicode.as_str()), ("Nobody", "\u{8ab0}\u{3082}"));
    assert_eq!((about.source.as_str(), about.tags.as_str(), about.map_id, about.set_id), ("A test", "made up", 4, 44));
    assert_eq!(map.named_colours, [("SliderBorder".to_string(), [4, 5, 6])]);
    assert_eq!(Beatmap::from_text(&map.to_text()), map);

    let bank = |name: &str| Beatmap::from_text(&format!("[General]\nSampleSet: {name}")).extras.default_bank;
    assert_eq!(["None", "Normal", "Soft", "Drum", "Loud"].map(bank), [Bank::Auto, Bank::Normal, Bank::Soft, Bank::Drum, Bank::Normal]);
}

#[test]
fn maps_can_be_read_from_a_file() {
    let text = made_up::map(0, 30);
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("made up.osu");
    std::fs::write(&path, &text).unwrap();
    let map = Beatmap::from_path(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(map, Beatmap::from_text(&text));
    assert!(Beatmap::from_path(&path).is_err());
}

#[test]
fn a_map_tells_about_itself() {
    let mut map = with_objects("0,0,0,1,0\n0,0,1000,2,0,L|100:0,1,100\n256,192,3000,12,0,4000\n0,0,9000,1,0");
    assert_eq!(map.counts(), [2, 1, 1]);
    assert_eq!(map.to_string(), map.to_text());
    assert_eq!(map.objects[0].sound_at(3), &map.objects[0].sound);
    assert_eq!((map.main_beat(), map.timing.bpm()), (300.0, (200.0, 200.0)));

    // The main tempo is the one that is heard the longest, not the one with the most lines.
    let tempos = "osu file format v14\n\n[TimingPoints]\n0,500,4,2,0,60,1,0\n1000,300,4,2,0,60,1,0\n8000,500,4,2,0,60,1,0\n\
                  9000,250,4,2,0,60,1,0\n\n[HitObjects]\n0,0,0,1,0\n0,0,8500,1,0";
    map = Beatmap::from_text(tempos);
    assert_eq!((map.main_beat(), map.timing.bpm()), (300.0, (120.0, 240.0)));
    map = Beatmap::default();
    assert_eq!((map.main_beat(), map.timing.bpm()), (0.0, (60.0, 60.0)));

    assert!(Break { start: 0.0, end: 650.0 }.counts() && !Break { start: 0.0, end: 649.0 }.counts());
}

#[test]
fn writes_what_it_read() {
    for mode in 0..4 {
        let map: Beatmap = made_up::map(mode, 300).parse().unwrap();
        let text = map.to_text();
        let again = Beatmap::from_text(&text);
        assert_eq!(map, again);
        assert_eq!(text, again.to_text());
    }
    // A tail with its own sound file, and a slider that starts with the same point three times.
    let own = with_objects("9,9,100,2,0,L|99:9,1,90,0|2,0:0|1:2:5:70:own.wav,0:0:0:0:\n9,9,900,2,0,B|9:9|9:9|50:50|99:9,1,90");
    assert_eq!((own.objects.len(), own.objects[0].sound_at(1).file.as_deref()), (2, Some("own.wav")));
    assert_eq!(own, Beatmap::from_text(&own.to_text()));
    for number in 0..made_up::OTHERS {
        let map: Beatmap = made_up::other(number).parse().unwrap();
        assert_eq!(map, Beatmap::from_text(&map.to_text()));
    }
}

#[test]
fn sliders_have_their_curves_and_sounds() {
    let map = with_objects("0,0,100,2,0,B|50:0|50:0|50:50,2,100,2|0|4,0:0|1:2|0:0,0:0:0:0:");
    let Kind::Slider(slider) = &map.objects[0].kind else { panic!("not a slider") };
    assert_eq!((slider.repeats, slider.path.length()), (1, 100.0));
    let curves: Vec<_> = slider.path.nodes().iter().map(|node| node.curve).collect();
    assert_eq!(curves, [Some(Curve::Bezier), Some(Curve::Bezier), None]);
    assert_eq!((slider.path.end().x, slider.path.end().y), (50.0, 50.0));
    assert_eq!([0, 1, 2].map(|node| map.objects[0].sound_at(node).bits), [2, 0, 4]);
}

#[test]
fn paths_can_be_followed() {
    let end_of = |curve: &str| {
        let map = with_objects(&format!("0,0,100,2,0,{curve},1,100"));
        let Kind::Slider(slider) = &map.objects[0].kind else { panic!("not a slider") };
        assert_eq!(slider.path.at(0.0), Point { x: 0.0, y: 0.0 });
        assert_eq!(slider.path.at(1.0), slider.path.end());
        slider.path.end()
    };
    // The length in the file counts, not where the last point is.
    assert_eq!(end_of("L|300:0"), Point { x: 100.0, y: 0.0 });
    assert_eq!(end_of("B|50:0"), Point { x: 100.0, y: 0.0 });
    // A round slider over (50, 50), stopped after 100 of its 157.
    let arc = end_of("P|50:50|100:0");
    assert!((arc.x - 70.8).abs() < 0.1 && (arc.y - 45.4).abs() < 0.1, "{arc:?}");
}

#[test]
fn old_files_are_read_like_they_were_meant() {
    let text = |version: u8| format!("osu file format v{version}\n[Difficulty]\nOverallDifficulty:7\n[HitObjects]\n1,2,1000,1,0");
    let (old, new) = (Beatmap::from_text(&text(4)), Beatmap::from_text(&text(14)));
    assert_eq!((old.objects[0].time, new.objects[0].time), (1024.0, 1000.0));
    // Before there was an approach rate, the overall difficulty stood for both.
    assert_eq!(old.settings.ar, 7.0);
}

#[test]
fn line_endings_do_not_matter() {
    let text = made_up::map(0, 80);
    let map = Beatmap::from_text(&text);
    assert_eq!(map, Beatmap::from_text(&text.replace('\n', "\r\n")));
    assert_eq!(map, Beatmap::from_bytes(format!("\u{feff}{text}").as_bytes()));
}

#[test]
fn colours_are_kept() {
    let map =
        Beatmap::from_text("osu file format v14\n[Colours]\nCombo1 : 255,128,64\nSliderBorder : 1,2,3\nCombo2 : 300,0,0\nCombo3 : 7,8,9");
    assert_eq!(map.colours, [[255, 128, 64], [7, 8, 9]]);
    assert_eq!(map.named_colours, [("SliderBorder".to_string(), [1, 2, 3])]);
    assert_eq!(Beatmap::from_text(&map.to_text()), map);
}

#[test]
fn numbers_are_read_in_every_form() {
    let map =
        with_objects("-0,+7,1000.5,1,0\n 12.9 ,007,2000,1,0\n600,-3,3000,1,0\n1e2,16777217,4000,1,0\n5,5,99999999999,1,0\n--1,5,5000,1,0");
    let objects: Vec<_> = map.objects.iter().map(|object| (object.at.x, object.at.y, object.time)).collect();
    assert_eq!(objects, [(0.0, 7.0, 1000.5), (12.0, 7.0, 2000.0), (512.0, 0.0, 3000.0)]);
    assert!(map.objects[0].at.x.is_sign_negative());
}

#[test]
fn lines_can_end_in_every_way() {
    let text = made_up::map(0, 50);
    let map = Beatmap::from_text(&text);
    for end in ["\r\n", "\r", "\n\n"] {
        assert_eq!(Beatmap::from_text(&text.replace('\n', end)), map);
    }
}

#[test]
fn paths_are_as_long_as_the_map_asks_for() {
    let node = |x, y, curve| Node { at: Point { x, y }, curve };
    let nodes = [node(0.0, 0.0, Some(Curve::Linear)), node(30.0, 0.0, None), node(30.0, 40.0, None)];
    let end = |wanted| {
        let path = Path::new(nodes.to_vec(), wanted);
        assert_eq!(path.at(1.0), path.end());
        (path.length(), path.end().x, path.end().y)
    };
    assert_eq!(end(None), (70.0, 30.0, 40.0));
    assert_eq!(end(Some(70.0)), (70.0, 30.0, 40.0));
    assert_eq!(end(Some(10.0)), (10.0, 10.0, 0.0));
    assert_eq!(end(Some(30.0)), (30.0, 30.0, 0.0));
    assert_eq!(end(Some(50.0)), (50.0, 30.0, 20.0));
    assert_eq!(end(Some(100.0)), (100.0, 30.0, 70.0));
    assert_eq!(end(Some(-5.0)), (0.0, 0.0, 0.0));
    assert_eq!(end(Some(0.0)), (0.0, 0.0, 0.0));
    // It can't be made longer if its last two points are the same.
    let twice = Path::new([nodes, [nodes[2]; 3]].concat(), Some(100.0));
    assert_eq!((twice.length(), twice.end()), (70.0, nodes[2].at));
    assert_eq!(Path::default().end(), Point::default());
    assert_eq!(-Point { x: 3.0, y: -4.0 }, Point { x: -3.0, y: 4.0 });
}
