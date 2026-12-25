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

use parsecore::{Beatmap, Curve, Kind, Mode, Node, Path, Point};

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
fn writes_what_it_read() {
    for mode in 0..4 {
        let map: Beatmap = made_up::map(mode, 300).parse().unwrap();
        let text = map.to_text();
        let again = Beatmap::from_text(&text);
        assert_eq!(map, again);
        assert_eq!(text, again.to_text());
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
    // It can't be made longer if its last two points are the same.
    let twice = Path::new([nodes, [nodes[2]; 3]].concat(), Some(100.0));
    assert_eq!((twice.length(), twice.end()), (70.0, nodes[2].at));
    assert_eq!(Path::default().end(), Point::default());
}
