//! The small signs of buttons and rows, drawn by hand to look like those of Desmos. `size` is the size Desmos gives its sign as a font (`font-size`), so
//! that a sign with the same number is as large.
use tiny_skia::{BlendMode, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Rect, Stroke, Transform};

macro_rules! icons {
    ($($name:ident $(($desmos:literal))? $shape:literal)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Icon { $($name),* }
        #[allow(dead_code)]
        pub const ALL: &[(Icon, &str)] = &[$((Icon::$name, concat!($($desmos)?))),*];
        const SHAPES: &[&str] = &[$($shape),*];
    };
}

// In a square of 90. Parts, one after the other, each begins with how it is drawn:
//   f fill, r3 fill with corners rounded by a line of 3, x cut out, x2 the same with rounded corners,
//   s8 line of 8 with round ends, b8 line with straight ends and corners, d8 such a line cut out
// then what is done to it: ~ mirrored left to right, @90 turned around the middle, *4 turned so often all around, +5,0 moved;
// then the path: M L C Z as everywhere (absolute), O x y r a circle, R x y w h r a rectangle with round corners.
icons! {
    // plain signs of the engine's own rows
    Dot "f O45 45 45"
    Ring "s7.2 O45 45 41.4"
    Closed "f M30.6 18 L63 45 L30.6 72 Z"
    Open "f M18 30.6 L72 30.6 L45 63 Z"

    Play ("play") "r3 M6.5 3.5 L83 44.5 L6.5 87 Z"
    Pause ("pause") "f R1 2 37 88 3 R52 2 37 88 3"
    PlayCircle ("play-circle") "s5 O45 45.5 35|r3 M37 33 L61 45.5 L37 58.5 Z"
    LoopBothWays ("arrow-two-way") "f M0.5 40 C1 27 6 19.3 17 19.3 L74 19.3 L74 30.3 L17 30.3 C10 30.3 6 33 0.5 40 Z|r2 M72.7 9 L88 25 L72.7 40.7 Z|f@180 M0.5 40 C1 27 6 19.3 17 19.3 L74 19.3 L74 30.3 L17 30.3 C10 30.3 6 33 0.5 40 Z|r2@180 M72.7 9 L88 25 L72.7 40.7 Z"
    LoopOneWay ("arrow-one-way") "f M0.5 40 C1 27 6 19.3 17 19.3 L74 19.3 L74 30.3 L17 30.3 C10 30.3 6 33 0.5 40 Z|r2 M72.7 9 L88 25 L72.7 40.7 Z|f+0,41 M0.5 40 C1 27 6 19.3 17 19.3 L74 19.3 L74 30.3 L17 30.3 C10 30.3 6 33 0.5 40 Z|r2+0,41 M72.7 9 L88 25 L72.7 40.7 Z"
    PlayOnce ("arrow-once") "f M0.5 55.5 C1 42 6 34.8 18 34.8 L73 34.8 L73 45.5 L18 45.5 C10 45.5 6 48 0.5 55.5 Z|r2 M72.7 24.5 L88 40 L72.7 56 Z|f O23 70.7 18.7|x M16.5 63.5 L23 57.5 L27.5 57.5 L27.5 83.5 L20.5 83.5 L20.5 66 L16.5 68 Z"
    PlayOn ("arrow-infinite") "f M0.5 54.5 C0 42 5 34.8 14 34.8 C20.5 35 20.5 45.3 14 45.3 C8 45.3 6 48 0.5 54.5 Z|f O27 40 5.3 O40.3 40 5.3 O53.5 40 5.3|f R62 34.7 15 10.6 5.3|r2 M72.7 24.5 L88 40 L72.7 56 Z"
    Wrench ("wrench") "s27 M15 75 L45 45|f O63 27.5 27|x M85 7.5 L57 17.5 L55 30 L64 39 L91 30 L100 20 Z|x O15 75 5"
    Gear ("settings") "f O45 45 33|r4*8 M38.5 2.5 L51.5 2.5 L55 16 L35 16 Z|x O45 45 16"
    // of the engine's own: a triangle with its corners
    Objects "s7 M16 72 L48 16 L76 60 Z|f O16 72 10 O48 16 10 O76 60 10"
    Plus ("plus") "f R0.7 35.5 89 19 5 R35.5 0.7 19 89 5"
    Minus ("minus") "f R0.7 35.5 89 19 5"
    Clear ("remove") "f@45 R-9 35.5 108 19 4 R35.5 -9 19 108 4"
    Undo ("undo") "f M1 31 C1 29 2.5 28.7 3.5 29.5 L15.7 40 C33 23 45 21.5 55 21.5 C70 21.5 82 30 89.5 38.5 L88 40.5 C78 34.5 73 34 67 34 C52 34 40 44 30 54 L41 65 C43 68 42 70 39 70 L5 70 C2 70 1 69 1 66 Z"
    Redo ("redo") "f~ M1 31 C1 29 2.5 28.7 3.5 29.5 L15.7 40 C33 23 45 21.5 55 21.5 C70 21.5 82 30 89.5 38.5 L88 40.5 C78 34.5 73 34 67 34 C52 34 40 44 30 54 L41 65 C43 68 42 70 39 70 L5 70 C2 70 1 69 1 66 Z"
    FoldAway ("hide") "s11 M43.7 7 L10.7 45.7 L43.7 84 M78.7 7 L45.7 45.7 L78.7 84"
    FoldDown ("hide-down") "s11@270 M43.7 7 L10.7 45.7 L43.7 84 M78.7 7 L45.7 45.7 L78.7 84"
    BringUp ("show-up") "s11@90 M43.7 7 L10.7 45.7 L43.7 84 M78.7 7 L45.7 45.7 L78.7 84"
    BringBack ("show") "s11~ M43.7 7 L10.7 45.7 L43.7 84 M78.7 7 L45.7 45.7 L78.7 84"
    Keyboard ("keyboard") "s5.5 R4 19 81.5 50 3|f R15 28.7 7.4 7.4 1 R28 28.7 7.4 7.4 1 R41 28.7 7.4 7.4 1 R54 28.7 7.4 7.4 1 R67 28.7 7.4 7.4 1 R23 42 7.4 7.4 1 R36.2 42 7.4 7.4 1 R49.2 42 7.4 7.4 1 R62 42 7.4 7.4 1 R28 54 36 7 1"
    Folder ("folder") "f M6 9 L28 9 C40 9 37 21 47 21 L83 21 C88 21 90 23 90 28 L90 75 C90 80 88 82 83 82 L7 82 C2 82 0 80 0 75 L0 15 C0 11 2 9 6 9 Z"
    FolderOpen ("folder-open") "b8 M5 73 L5 23 C5 19 6.5 17 10.5 17 L33 17 L41 25 L74 25 C77 25 78 27 78 30 M12 70 L22 42 L83 42 L74 71 C73 73.5 72 74 69 74 L10 74 C7 74 5 73 5 69|x M74 29.5 L86 29.5 L86 37 L74 37 Z"
    Quote ("text") "f M0 87 L0 49 C0 25 12 10 29 4.5 L36 16.5 C24 22 17 32 17 51 L33.5 51 L33.5 87 Z|f+53.3,0 M0 87 L0 49 C0 25 12 10 29 4.5 L36 16.5 C24 22 17 32 17 51 L33.5 51 L33.5 87 Z"
    Quotes ("new-note") "f M0.5 62.7 L0.5 46 C1 36 5 30.5 12 28 L14.7 32.7 C10 35 7.7 40 7.7 47.3 L14.4 47.3 L14.4 62.7 Z|f+22.7,0 M0.5 62.7 L0.5 46 C1 36 5 30.5 12 28 L14.7 32.7 C10 35 7.7 40 7.7 47.3 L14.4 47.3 L14.4 62.7 Z|f@180 M0.5 62.7 L0.5 46 C1 36 5 30.5 12 28 L14.7 32.7 C10 35 7.7 40 7.7 47.3 L14.4 47.3 L14.4 62.7 Z|f@180+22.7,0 M0.5 62.7 L0.5 46 C1 36 5 30.5 12 28 L14.7 32.7 C10 35 7.7 40 7.7 47.3 L14.4 47.3 L14.4 62.7 Z"
    Warning ("error") "r6 M45 9 L86.5 82 L3.5 82 Z|x R39.3 31 11.4 26 2 R39.3 63.3 11.4 11 2"
    Curve ("parametric-solid") "s11 M2.7 65 C14 65 17 27 30 27 C43 27 46 65 59 65 C72 65 75 27 87 27"
    CurveDashed ("parametric-dashed") "s11 M2.7 65 C7 65 10 61 12 55 M19.3 39 C22 32 25 27 30 27 C35 27 38 32 41 39 M48 54 C51 61 54 65 59 65 C64 65 67 60 70 52 M77 36 C80 30 83 27 87 27"
    CurveDotted ("parametric-dotted") "f O2 65 5.6 O12.7 53 5.6 O19.7 38 5.6 O30.3 26.3 5.6 O41 38 5.6 O48 53 5.6 O58.7 65 5.6 O69.3 53 5.6 O76.3 38 5.6 O87 26 5.6"
    CurveFilled ("parametric-filled") "f M5.5 62 L8 60 C17 45 21 26 30 26 C40 26 48 65 59 65 C68 65 72 46 78 34 C80 31 84 31 84 35 C84.5 75 74 88.5 46 88.5 C20 88.5 7 78 5.5 62 Z"
    LinesSolid ("lines-solid") "s7.3 M21 71 L29 30 L54 57 L70 19"
    LinesPoints ("lines-points") "s7.3 M20.7 71 L29.5 32 L55 56 L69 20|f O28.5 32 9.5 O69 20 9.5 O55 56 9.5 O20.7 71 9.5"
    LineSolid ("line-solid") "s10.6 M13.3 77 L76.7 13.7"
    LineDashed ("line-dashed") "s10.6 M13.3 77 L22.5 67.5 M40 51.5 L52 39.5 M66.5 24 L76.7 13.7"
    LineDotted ("line-dotted") "f O13.3 77 5.6 O26 64.5 5.6 O38.6 51.8 5.6 O51.2 39.2 5.6 O64 26.5 5.6 O76.6 14 5.6"
    LineThickness ("line-thickness") "f R4 14.7 82 6.5 0 R4 34.7 82 11 0 R4 58.7 82 17.3 0"
    Opacity ("opacity") "s5.6 R7 6 59 59 12|s5.6 R25.3 24.7 59.5 59.5 12|x2 M66 22 L69 22 L69 24 L66 24 Z|f R22.5 22 47 47 12"
    Points ("points") "f O28 32 9.5 O69 20 9.5 O55 56 9.5 O20.7 71 9.5"
    Point ("point-closed") "f O45 45.5 17"
    PointOpen ("point-open") "s7 O45 45.5 13.5"
    PointCross ("point-cross") "s8 M31.5 32 L58.5 59 M58.5 32 L31.5 59"
    PointPlus ("point-plus") "f R28 41.7 34.3 7.5 2 R41.3 28.7 7.5 34 2"
    PointSquare ("point-square") "f R28 28 34 34.5 0"
    PointTriangle ("point-triangle") "f M45 28.7 L65 62 L25.3 62 Z"
    PointDiamond ("point-diamond") "f M45 27.3 L63.3 45.5 L45 63.7 L27 45.5 Z"
    PointStar ("point-star") "f M45.5 26 L50.5 41 L66 41 L53.5 50.5 L58 65 L45.3 56 L32.5 65.5 L37 50.5 L25 41 L40.7 41 Z"
    Polygon ("polygon-solid") "s5 M25 27.5 L65.5 49.5 L36.5 63.5 Z"
    PolygonDashed ("polygon-dashed") "s5 M26 27.5 L28 29 M35.5 34 L41 37 M49.5 41.5 L54.5 44 M62 48 L65 49.5 L62 51 M54 54.5 L47 58 M39 62 L36.5 63.5 L35.5 61.5 M33.5 54 L31.5 47 M29.5 41.5 L28 36"
    PolygonDotted ("polygon-dotted") "f O25.7 27.7 2.9 O33.3 32 2.9 O41 36.5 2.9 O48.7 41 2.9 O56.3 45.3 2.9 O64 49.5 2.9 O57 53 2.9 O50 56.5 2.9 O43 60 2.9 O36 63.7 2.9 O33.5 54.5 2.9 O31 45.7 2.9 O28.5 36.7 2.9"
    Cube ("3d-cube") "b3.6 M3 19.3 L33.8 4 M33.8 4 L87 12 M87 12 L57.4 28 M57.4 28 L3 19.3 M3 78 L33.8 62 M33.8 62 L87 72 M87 72 L57.4 86.5 M57.4 86.5 L3 78 M3 19.3 L3 78 M33.8 4 L33.8 62 M87 12 L87 72 M57.4 28 L57.4 86.5"
    Depth ("3d-perspective") "b3.2 M3.8 18.9 L31.4 15.4 M31.4 15.4 L65.1 18.9 M65.1 18.9 L50.2 22.4 M50.2 22.4 L3.8 18.9 M8.4 61.8 L31.4 47.2 M31.4 47.2 L61.4 54.8 M61.4 54.8 L47.1 76.5 M47.1 76.5 L8.4 61.8 M3.8 18.9 L8.4 61.8 M31.4 15.4 L31.4 47.2 M65.1 18.9 L61.4 54.8 M50.2 22.4 L47.1 76.5|s1.4 M3.8 18.9 L7.6 18.6 M10.7 18.4 L14.5 18.1 M17.6 17.9 L21.4 17.7 M24.5 17.4 L28.4 17.2 M31.5 17 L35.3 16.7 M38.4 16.5 L42.2 16.2 M45.3 16 L49.1 15.7 M52.3 15.5 L56.1 15.2 M59.2 15 L63 14.7 M66.1 14.5 L69.9 14.2 M73.1 14 L76.9 13.8 M80 13.5 L83.8 13.3 M65.1 18.9 L68.1 18.1 M70.6 17.4 L73.6 16.6 M76 16 L79 15.2 M81.5 14.5 L84.5 13.7 M50.2 22.4 L54.2 21.4 M57.5 20.5 L61.6 19.5 M64.9 18.7 L68.9 17.6 M72.2 16.8 L76.3 15.8 M79.6 14.9 L83.6 13.9 M31.4 47.2 L34.8 45.2 M37.6 43.5 L41 41.4 M43.8 39.6 L47.1 37.6 M49.9 35.8 L53.3 33.8 M56.1 32 L59.5 30 M62.3 28.2 L65.7 26.2 M68.4 24.5 L71.8 22.4 M74.6 20.6 L78 18.6 M80.8 16.9 L84.2 14.8 M61.4 54.8 L63.4 51.5 M65.1 48.8 L67.1 45.5 M68.7 42.8 L70.7 39.6 M72.4 36.9 L74.4 33.6 M76 30.9 L78 27.6 M79.6 25 L81.6 21.7 M83.3 19 L85.3 15.7"
    Net "b5 M2.5 2.5 L87.5 2.5 L87.5 87.5 L2.5 87.5 Z|b6.5 M45 2.5 L45 87.5 M2.5 45 L87.5 45|b2.6 M16.7 2.5 L16.7 87.5 M2.5 16.7 L87.5 16.7 M30.8 2.5 L30.8 87.5 M2.5 30.8 L87.5 30.8 M59.2 2.5 L59.2 87.5 M2.5 59.2 L87.5 59.2 M73.3 2.5 L73.3 87.5 M2.5 73.3 L87.5 73.3"
    Surface ("3d") "f M22 44.4 C25 36 31 27.1 36.5 27.1 C41 27.1 45 31 47.6 35 C41 40 36.5 48 34.5 57 C33 61 32 62.7 30.2 62.7 C26 62.7 23.5 54 22 44.4 Z|f M37 57.5 C38.5 47 45 35 55.4 35 C62 35 67.5 43 69.1 49.5 C68 55 65 60.2 61.6 60.2 C57.5 60.2 55 46.7 47.6 46.7 C43.5 46.7 40 52 37 57.5 Z"
    PolygonFilled ("polygon-filled") "f M26 28 L64.7 49.5 L37 63 Z"
    ShadeBelow ("shaded-inequality-shade2") "f M77 14.5 C95 34 93 62 76 77.5 C58 94 32 93 14.3 77.7 Z"
    ShadeLine ("shaded-inequality-dash") "b7.5 M11 79 L19 71 M29 61 L41 49 M49 41 L61 29 M68 22 L76 14"
    Move ("move") "r3*4 M45 4 L60.5 18.5 L29.5 18.5 Z|b10.7 M45 10 L45 80 M10 45 L80 45"
    MoveAcross ("move-horizontal") "r3 M3.5 45.5 L18 30.5 L18 60.5 Z|r3~ M3.5 45.5 L18 30.5 L18 60.5 Z|b10.7 M15 45.5 L75 45.5"
    MoveUpDown ("move-vertical") "r3@90 M3.5 45.5 L18 30.5 L18 60.5 Z|r3@270 M3.5 45.5 L18 30.5 L18 60.5 Z|b10.7 M45 15 L45 75"
    Picture ("new-image") "b5.3 M2.7 11.7 L87 11.7 L87 79 L2.7 79 Z|f M11.5 70.5 L28.5 26.5 L51 54 L62 46 L78.5 70.5 Z|f O70.5 28.5 8.5"
    Table ("new-table") "b4.5 M3.2 4.2 L87.4 4.2 L87.4 86.8 L3.2 86.8 Z|f R1 2 88.7 24 0|b2.7 M45.3 26 L45.3 86 M3 45.5 L87 45.5 M3 66.7 L87 66.7"
    CreateTable ("create-table") "b3 M3 5.5 L62 5.5 L62 64 L3 64 Z|f R1.5 4 62 17.5 0|b2 M32.5 21 L32.5 64 M3 34.5 L62 34.5 M3 49 L62 49|x O64.5 63 22|s4 O64.5 63 22|s4 M54 63 L75 63 M64.5 52.5 L64.5 73.5"
    Ticker ("new-ticker") "s8 M14 72 L35.5 20 C37 16 39 14 42 14 L50 14 C53 14 55 16 56.5 20 L78 72|r6 M15 68 L75 68 L79 78 C80 85 76 87 72 87 L18 87 C13 87 10 84 11 78 Z|s7 M21.5 4.5 L49 67"
    Metronome ("metronome") "s8 M14 72 L35.5 20 C37 16 39 14 42 14 L50 14 C53 14 55 16 56.5 20 L78 72|r6 M15 68 L75 68 L79 78 C80 85 76 87 72 87 L18 87 C13 87 10 84 11 78 Z"
    Home ("home") "b9 M3 49 L45 16 L87 49|f R62.7 11 13.6 24 1 R70 30 6.3 8 0|r2 M14.7 52 L45 27 L75.3 52 L75.3 79 L53 79 L53 60 L36.7 60 L36.7 79 L14.7 79 Z"
    Find ("search") "s13.5 O38 38.3 31|s12 M64 64 L83.5 84"
    ZoomIn ("zoom-fit") "s9.4 O41.7 41.5 30.3|s9 M66.7 67.5 L79 80|f R24.5 37.7 34.5 7.5 3.7 R37.9 24.5 7.5 34.5 3.7"
    Pencil ("pencil") "f M1 65 L49 17 L73.7 41.5 L25 90 L1 90 Z|r3 M55.5 12.7 L66 2.7 C68 1.5 70 2 72 4 L87 18.5 C89 21 88.5 23 88 24 L78 34.7 Z|x M7.5 70 L14 64 L27 77 L21 84 L15 84 L15 76 L7.5 76 Z|d2.2 M18 60 L52 27"
    Duplicate ("duplicate") "b6 M28 71 L6.7 71 L6.7 27 L28 4 L66.3 4 L66.3 18|b5 M28.7 4 L28.7 27 L7 27|b6 M26.3 43 L48 20.3 L83.7 20.3 L83.7 87.7 L26.3 87.7 Z|b5 M48.7 20 L48.7 43 L26 43"
    Trash ("trashcan") "s5 M32 17 C32 9 36 8.5 40 8.5 L50 8.5 C56 8.5 60 10 60 17|r2 M13 17.5 L76 17.5 L77.5 26 L12 26 Z|r3 M18.5 35 L71.5 35 L68 83 L22 83 Z|d2.6 M26 40 L29 79"
    Question ("question-sign") "f O45 45.3 44.3|d14 M31 29 C42 18 59 24 57.5 36 C56 46 45 47 45 59|x R38 63 13.3 13 2"
    Info ("info") "f O45 45.5 43.5|x O45 23.3 6.3|d10 M37 42 C46 33 49 37 46.5 47 C43 60 42 66 42 68|x M34 42 C42 30 53 34 51 43 L46 65 C45 72 50 68 53 63.5 L56 66 C52 74 36 80 36 67 L40.5 44 C41 40 39 41 36.5 43.5 Z"
    Lock ("lock") "s10 M25.5 44 L25.5 26 C25.5 0 64.5 0 64.5 26 L64.5 44|f R8.7 41 72.6 49 5"
    Wave ("sound-wave") "s6.3 M8.1 39.2 L8.1 44.8 M17.4 29.3 L17.4 54.7 M26.7 24.9 L26.7 59.1 M35.7 36.5 L35.7 47.5 M45 24.9 L45 59.1 M54 14.8 L54 69.2 M63.3 36.5 L63.3 47.5 M72.6 29.3 L72.6 54.7 M81.9 39.8 L81.9 44.2"
    Struck "b18 M14.5 75.5 L76 15"
    Strike "b9 M17.5 72.5 L73 18"
    Volume ("volume") "r4 M9 34 L25.3 34 L47 16.7 L47 73.2 L25.3 55.8 L9 55.8 Z|s6.5 M59 33 C68.3 38 68.3 52 59 57 M69.5 22.3 C83 34 83 56 69.5 67.5"
    Matrix ("matrix") "s5.3 M28.7 21.5 L21.6 21.5 L21.6 68 L28.7 68 M61.3 21.5 L68.5 21.5 L68.5 68 L61.3 68|f R31.2 31 11.2 11.2 2.5 R47.2 47.2 11.2 11.2 2.5"
    Backspace ("delete") "r3 M2.5 45.7 L29 18.2 L85 18.2 C87 18.2 87.8 19 87.8 21 L87.8 70 C87.8 72 87 73.2 85 73.2 L29 73.2 Z|d9.5 M38.8 30.2 L69.8 61.2 M69.8 30.2 L38.8 61.2"
    Shift ("shift") "r6 M45 5 L77.5 37 L12.5 37 Z|f R32 38 25.3 51 2"
    CaretDown ("caret-down") "r9 M5 25 L85 25 L45 66 Z"
    CaretRight ("caret-right") "r9@270 M5 25 L85 25 L45 66 Z"
    CaretUp ("caret-up") "r9@180 M5 25 L85 25 L45 66 Z"
    ChevronLeft ("chevron-left") "b16 M64 10 L29.5 45.5 L64 81"
    ChevronRight ("chevron-right") "b16~ M64 10 L29.5 45.5 L64 81"
    ThinLeft ("thin-arrow-left") "s11 M61 7 L28 45.7 L61 84"
    ThinRight ("thin-arrow-right") "s11~ M61 7 L28 45.7 L61 84"
    ThinDown ("thin-arrow-down") "s11@270 M61 7 L28 45.7 L61 84"
    ThinUp ("thin-arrow-up") "s11@90 M61 7 L28 45.7 L61 84"
    Check ("check") "b16 M5 37.5 L34.7 66 L84 19"
    Reset ("reset") "s12.6 M7.5 54.5 C11.5 72 27 83.5 45 83.5 C66 83.5 83 66.5 83 45.5 C83 24.5 66 7.5 45 7.5 C35 7.5 26 11 20 16|r3 M4.5 4 L32 31 L31 32.5 L4.5 32.5 Z"
    ArrowLeft ("arrow-left") "r2 M2 45.5 L16.5 30.5 L16.5 60.5 Z|f R15 40.3 73 10.4 1.5"
    ArrowRight ("arrow-right") "r2~ M2 45.5 L16.5 30.5 L16.5 60.5 Z|f~ R15 40.3 73 10.4 1.5"
    Enter ("arrow-enter") "r2 M2 53 L15 40 L15 66 Z|b8 M14 53 L68 53 C78 53 84.3 46 84.3 38 L84.3 24.5"
    Hamburger ("hamburger") "f R1 8.3 88.3 13 3 R1 39.3 88.3 13 3 R1 70.7 88.3 13 3"
    HistogramFilled ("histogram-fill") "f R37.3 19.3 15.7 40 2 R25.3 42.3 39.4 27.5 2 R49 31.3 15.7 38.5 2"
    Histogram ("histogram") "s3.6 M27.7 44.3 L38.3 44.3 L38.3 21.3 L50.7 21.3 L50.7 33.3 L62.7 33.3 L62.7 67.7 L27.7 67.7 Z M38.3 44 L38.3 67 M50.7 33 L50.7 67"
    Boxplot ("boxplot") "s5 M21 39.5 L21 50.5 M69 39.5 L69 50.5|b4 M21 45.5 L36 45.5 M57 45.5 L69 45.5|s4.6 R37 36 19.5 18.5 1|b4 M47.5 36 L47.5 54"
    Dots ("dotplot-default") "f O45 23 5 O45 36.3 5 O58.4 36.3 5 O31.5 49.6 5 O45 49.6 5 O58.4 49.6 5 O31.5 63 5 O45 63 5 O58.4 63 5"
    DotsOpen ("dotplot-open") "s2.7 O45 23 3.7 O45 36.3 3.7 O58.4 36.3 3.7 O31.5 49.6 3.7 O45 49.6 3.7 O58.4 49.6 3.7 O31.5 63 3.7 O45 63 3.7 O58.4 63 3.7"
    DotsCross ("dotplot-cross") "s3.2 M41.8 19.8 l6.4 6.4 m0 -6.4 l-6.4 6.4 M41.8 33.1 l6.4 6.4 m0 -6.4 l-6.4 6.4 M55.2 33.1 l6.4 6.4 m0 -6.4 l-6.4 6.4 M28.3 46.4 l6.4 6.4 m0 -6.4 l-6.4 6.4 M41.8 46.4 l6.4 6.4 m0 -6.4 l-6.4 6.4 M55.2 46.4 l6.4 6.4 m0 -6.4 l-6.4 6.4 M28.3 59.8 l6.4 6.4 m0 -6.4 l-6.4 6.4 M41.8 59.8 l6.4 6.4 m0 -6.4 l-6.4 6.4 M55.2 59.8 l6.4 6.4 m0 -6.4 l-6.4 6.4"
    Insert ("insert") "s6 R4 12 71 72 3|f R3 11 24 74 3|b5 M26 63 L74 63|r2 M39 27 L39 47 L60 47 Z|s5 M46 40 L83 4"
    Ellipsis ("ellipsis-vertical") "f O45 17 9.5 O45 47 9.5 O45 78 9.5"
    BellDots ("distribution-dotted") "f O11 54.8 4 O22 52.4 4 O31 45.8 4 O40.3 38 4 O50 38 4 O59 45.8 4 O68.4 52.4 4 O79 54.8 4"
    Bell ("distribution") "b7 M-3 54.5 L12 54.5 C28 54.5 34 36.5 45 36.5 C56 36.5 62 54.5 78 54.5 L93 54.5"
    BellLarge ("distribution-large") "s4.5 M1 79.5 C18 79.5 23 68 30 48 C36 30 39.5 21 44.5 21 C49.5 21 53 30 59 48 C66 68 71 79.5 88 79.5"
    BellEnds ("distribution-ends") "f M4 82 C18 81 24 71 29 59 L29 82 Z|f M85 82 C71 81 65 71 60 59 L60 82 Z"
    Needle ("needle") "f M45 0 L57.4 45 L45 90 L32.6 45 Z"
    Bar ("bar") "f R43.33 3.33 3.33 40 1.67"
    BarEdge ("bar-edge") "f R41.67 1.67 6.67 43.33 3.33"
    Slash ("slash") "f R42.8 5 4.4 80 0"
    Shuffle ("randomize") "s11 M1 15 C18 15 26 20 36 34 M1 75 C40 75 36 16 72 16 M51 57 C56 66 62 72 72 72|f M70 -1 L93 15.5 L70 33 Z|f M70 55 L93 72 L70 89 Z"
    BellFilled ("distribution-fill") "f M9.7 58 L9.7 51 C28 50 34 33 45 33 C56 33 62 50 76.5 51 L76.5 58 Z"
    PaperSquare ("cartesian") "b1.8 M14.7 1 L14.7 89.5 M29.4 1 L29.4 89.5 M44.5 1 L44.5 89.5 M59.3 1 L59.3 89.5 M74 1 L74 89.5 M1 15.5 L89 15.5 M1 30 L89 30 M1 45 L89 45 M1 60 L89 60 M1 75 L89 75"
    PaperRound ("polar") "s1.8 O45 45.5 14.3 O45 45.5 30.5|b1.8*12 M45 1 L45 42"
    Randomize ("randomize") "s12.6 M6.5 17 C22 18 29 27 34 33|b5 M31 45 L43 28|s12.6 M6.5 74 C41 73 33 21 74 18|r2 M71.7 2 L88.5 18.7 L71.7 36.5 Z|s12.6 M54 56 C59 64 66 71 74 72.5|d4 M41 57 L51.5 44|r2 M71.7 54 L88.5 71.7 L71.7 89 Z"
    Brackets ("lists") "s7.5 M23.5 11 L13.3 11 L13.3 79.5 L23.5 79.5 M71.5 11 L82 11 L82 79.5 L71.5 79.5"
    Eye ("eye") "f M1 45.5 C22 5 68 5 89 45.5 C68 86 22 86 1 45.5 Z|x O45 45.5 19|f O45 45.5 11"
    Gallery ("gallery") "f R21 5 66 66 8|x M33.5 54.5 L44.5 40 L51.5 48 L60.5 35.5 L74.5 54.5 Z|b8 M8.7 22 L8.7 83 L70 83"
    Interact ("interact") "s8+-3,-2 M25.5 38 C15 28 22 11.5 37 11.5 C52 11.5 59 28 48.5 38 M37 26 L37 66 M20 54 L42 80 C43 81.5 44 82 47 82 L68 82 C73 82 76 79 76 74 L76 56 C76 50 73 47.5 68 47.5 L50 47.5 M20 54 L34 62"
    Angle ("angle") "s7 M65 16.7 L4.5 74.3 L85 74.3|b6 M37 45 C46 52 51 62 51 72"
    Replace ("replace") "s6 R6 5 31 30 5 R53 56 31 31 5|b6 M46 20 L66 20 L66 42|b6 M54 33 L66 45 L78 33"
    Contrast ("contrast") "s8 O45 45.5 38|f M45 18 C63 18 72 32 72 45.5 C72 59 63 73 45 73 Z"
}

impl Icon {
    /// it stands in a line of letters in Desmos
    pub fn in_a_line(self) -> bool {
        use Icon::*;
        matches!(self, Play | Pause | LoopBothWays | LoopOneWay | PlayOnce | PlayOn | Plus | Minus | Gear | FoldAway | FoldDown | Undo | Redo | Folder | Metronome | Question | Warning | Wrench | ZoomIn | Points | CaretUp | CaretDown)
    }
}
pub type Drawn = ([f32; 2], [u32; 2], Vec<u8>);

/// a sign in white on nothing; its square of `s` pixels begins at 0, 0
pub fn draw(which: u16, s: f32, turned: u16, by: [f32; 2]) -> Option<Drawn> {
    draw_parts(SHAPES.get(which as usize)?, s, Transform::from_rotate_at(turned as f32, 45.0, if which == Icon::Bar as u16 || which == Icon::BarEdge as u16 { 43.33 } else { 45.0 }), by)
}
/// the same for parts that are written while the program runs
pub fn draw_text(parts: &str, s: f32, by: [f32; 2]) -> Option<Drawn> {
    draw_parts(parts, s, Transform::identity(), by)
}
fn draw_parts(parts: &str, s: f32, turned: Transform, by: [f32; 2]) -> Option<Drawn> {
    let u = s / 90.0;
    // a little air, for what reaches out of the square
    let air = (s * 0.06).ceil().max(1.0);
    let side = (s + 2.0 * air + by[0].max(by[1])).ceil() as u32;
    let mut pixels = vec![0; (side * side * 4) as usize];
    let mut map = PixmapMut::from_bytes(&mut pixels, side, side)?;
    let place = Transform::from_translate(air + by[0], air + by[1]).pre_scale(u, u).pre_concat(turned);
    for part in parts.split('|').filter(|p| !p.is_empty()) {
        let (head, body) = part.split_once(' ').map(|(h, b)| if h.contains(['M', 'O', 'R']) { let k = h.find(['M', 'O', 'R']).unwrap(); (&part[..k], &part[k..]) } else { (h, b) })?;
        let path = path(body)?;
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.set_color(tiny_skia::Color::WHITE);
        // "s11~", "f@180+22,0"
        let how = head.chars().next()?;
        let end = head[1..].find(['~', '@', '*', '+']).map_or(head.len(), |k| k + 1);
        let wide: Option<f32> = head[1..end].parse().ok();
        let (mut to, mut times, mut rest) = (Transform::identity(), 1, &head[end..]);
        while !rest.is_empty() {
            let end = rest[1..].find(['~', '@', '*', '+']).map_or(rest.len(), |k| k + 1);
            let said = &rest[1..end];
            match rest.as_bytes()[0] {
                b'~' => to = to.pre_concat(Transform::from_row(-1.0, 0.0, 0.0, 1.0, 90.0, 0.0)),
                b'@' => to = to.pre_concat(Transform::from_rotate_at(said.parse().ok()?, 45.0, 45.4)),
                b'*' => times = said.parse().ok()?,
                _ => { let (x, y) = said.split_once(',')?; to = to.pre_translate(x.parse().ok()?, y.parse().ok()?); }
            }
            rest = &rest[end..];
        }
        if matches!(how, 'x' | 'd') {
            paint.blend_mode = BlendMode::DestinationOut;
        }
        for k in 0..times {
            let to = place.pre_concat(Transform::from_rotate_at(360.0 / times as f32 * k as f32, 45.0, 45.4)).pre_concat(to);
            if matches!(how, 'f' | 'r' | 'x') {
                map.fill_path(&path, &paint, FillRule::Winding, to, None);
            }
            if let Some(width) = wide {
                let straight = matches!(how, 'b' | 'd');
                // never thinner than most of a pixel
                let width = if how == 's' || straight { width.max(0.8 / u) } else { width };
                let line = Stroke { width, line_cap: if straight { LineCap::Butt } else { LineCap::Round }, line_join: if straight { LineJoin::Miter } else { LineJoin::Round }, ..Default::default() };
                map.stroke_path(&path, &paint, &line, to, None);
            }
        }
    }
    Some(([-air, -air], [side, side], pixels))
}

/// M L C Z and m l with absolute or relative places, O a circle, R a rectangle
fn path(text: &str) -> Option<Path> {
    let mut b = PathBuilder::new();
    let (mut n, mut at) = (vec![], (0.0, 0.0));
    let letters: Vec<usize> = text.char_indices().filter(|(_, c)| c.is_ascii_alphabetic()).map(|(i, _)| i).chain([text.len()]).collect();
    for k in 0..letters.len() - 1 {
        n.clear();
        n.extend(text[letters[k] + 1..letters[k + 1]].split_whitespace().filter_map(|x| x.parse::<f32>().ok()));
        match (text.as_bytes()[letters[k]], n.as_slice()) {
            (b'M', &[x, y]) => { b.move_to(x, y); at = (x, y); }
            (b'L', &[x, y]) => { b.line_to(x, y); at = (x, y); }
            (b'm', &[x, y]) => { at = (at.0 + x, at.1 + y); b.move_to(at.0, at.1); }
            (b'l', &[x, y]) => { at = (at.0 + x, at.1 + y); b.line_to(at.0, at.1); }
            (b'C', &[x1, y1, x2, y2, x, y]) => { b.cubic_to(x1, y1, x2, y2, x, y); at = (x, y); }
            (b'Z', _) => b.close(),
            (b'O', &[x, y, r]) => b.push_circle(x, y, r),
            (b'R', &[x, y, w, h, r]) if r > 0.0 => rounded(&mut b, x, y, w, h, r),
            (b'R', &[x, y, w, h, _]) => b.push_rect(Rect::from_xywh(x, y, w, h)?),
            _ => return None,
        }
    }
    b.finish()
}
pub fn rounded(b: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.4477;
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + k, x + k, y, x + r, y);
    b.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// with ICONS=file.rgba: all of them, 90 pixels large, 11 in a row, for a look (tools/icons.py puts them beside Desmos's)
    #[test]
    fn every_icon_draws() {
        let cell = 126usize;
        let rows = ALL.len().div_ceil(11);
        let mut sheet = vec![0u8; 11 * cell * rows * cell];
        for (k, (i, name)) in ALL.iter().enumerate() {
            for size in [9.0, 16.0, 90.0] {
                let Some((off, [w, h], pixels)) = draw(*i as u16, size, 0, [0.0; 2]) else { panic!("{i:?} doesn't draw") };
                assert!(pixels.iter().any(|&p| p > 60), "{i:?} {name} is empty at {size}");
                if size == 90.0 {
                    for y in 0..h as usize {
                        for x in 0..w as usize {
                            let (sx, sy) = ((k % 11 * cell + 18 + x) as i32 + off[0] as i32, (k / 11 * cell + 18 + y) as i32 + off[1] as i32);
                            sheet[sy as usize * 11 * cell + sx as usize] = pixels[(y * w as usize + x) * 4 + 3];
                        }
                    }
                }
            }
        }
        if let Ok(f) = std::env::var("ICONS") {
            std::fs::write(&f, &sheet).unwrap();
            std::fs::write(f + ".txt", ALL.iter().map(|a| format!("{:?} {}\n", a.0, a.1)).collect::<String>()).unwrap();
        }
    }
}
