//! Cute pixel sprites, drawn from embedded colour grids.
//!
//! Each robot, slag creature and the Furnace Heart is a small grid of palette
//! indices. On first use the grid is rasterised once into a GPU texture (POINT
//! filtered, so it stays crisp and pixelated at any size) and cached for the
//! rest of the run. A frame then draws one textured quad per creature instead
//! of a dozen shapes: the looks are richer and the handheld does far less work.

use crate::gfx::{rgb, v};
use crate::weapon_art::WEAPON_SPRITES;
use forge_core::content::Character;
use forge_core::EnemyKind;
use raylib_sys::{self as ffi, Color, Rectangle, Vector2};
use std::cell::OnceCell;

/// A sprite's grid: palette + one string per row, '.' is transparent.
pub struct SpriteDef {
    pub n: usize,
    pub palette: &'static [u32],
    pub rows: &'static [&'static str],
}


/// Apprentice.
static SPRITE_PLAYER_APPRENTICE: SpriteDef = SpriteDef {
    n: 32,
    palette: &[0x281512, 0x4E2F1C, 0x8F5B34, 0xFF9A47, 0x1F7F96, 0x55D4EC, 0xE8702B, 0xB0451B, 0xC9F7FF, 0xF2C48A, 0xFFE9C6, 0xFFF7E2, 0xD9A678, 0xFFFFFF, 0xC98B55, 0xFF8FA3, 0xFF6F7F, 0x3A2014, 0xC9501F, 0xFF8A2E, 0xFFF3B0, 0xFFC24A],
    rows: &[
        ".........011110..011110.........",
        ".......0011222100112211000......",
        "......031124542111454211670.....",
        ".....03312488599995884216660....",
        "....0333124454999945442116660...",
        "...073331124442111444211666670..",
        "..0766333112221aa11221166666670.",
        "..076666bb1001bbaa1001aa6666670.",
        ".011166caa0d00aaaadd00aaa661110.",
        "011e11caa0ddd00aa0dd000aaa11e110",
        "01eee1caa00d000aa0dd000aaa1eee10",
        "011e11caa000000aa000000aaa11e110",
        ".01116cafff00daaaa000fffaa71110.",
        "..07666fffff00000000fffffa77770.",
        "..07666fffffaaggggaafffff777770.",
        "..077666fffaaaggggaaafff777770..",
        "...0766666aaaahhhhaaaaa6777770..",
        "....076666666hhhhhh6666677770...",
        ".....0776666hhiiiihh66666770....",
        "....0667777hhiijjiihh7777770....",
        "...07637666hiijkjjiih66667770...",
        "...07667666hihhhhhhih66667670...",
        "...07667666hijkkkljih66667670...",
        "....0767666hihhhhhhih7666770....",
        ".....0776667hiilliih7777670.....",
        "......0077777hiiiih7777770......",
        ".......0777777hhhh77777770......",
        "......012777777777777777770.....",
        "......012277777777777777110.....",
        "......011111177000777711110.....",
        ".......01111110...01111110......",
        "........000000.....000000.......",
    ],
};

/// Rigger.
static SPRITE_PLAYER_RIGGER: SpriteDef = SpriteDef {
    n: 32,
    palette: &[0x281512, 0xA86A16, 0xE8A22E, 0xFFF0B0, 0xFFC857, 0x2E353D, 0x566472, 0xFFF3A8, 0x3E556E, 0xFFFFFF, 0x9FBED8, 0x6F8CA8, 0xFFF3DC, 0xF2DFC0, 0x8B9AA9, 0xC29A7A, 0xFF8FA3, 0x3A2014, 0xC9501F, 0xFF8A2E, 0xFFF3B0, 0xFFC24A],
    rows: &[
        "..........001111111100..........",
        ".........01122233222110.........",
        "........01434425512222100.......",
        ".......0143334677622222180......",
        "......012443467997622222180.....",
        ".....0a122444677776222221b80....",
        "....08a124444467762222221bb80...",
        "...088ba11111115511111112bb880..",
        "...08bbbc222222222222222bbbb80..",
        "..055bbbcc112222222211ddbbb550..",
        ".05ee5bfd00001111110000dd855e50.",
        ".05ee5bfdd9000dddd0000ddd85eee0.",
        ".05ee5bfd099900dd099900dd85eee0.",
        "..0eebbfd000000dd000000dd885e0..",
        "...08bbbgggg09dddd000gggd88880..",
        "...08bbggggggddddd00ggggg88880..",
        "...088bgggggg0dd099dggggg8880...",
        "....08bbggegdd00hhdddgeg88880...",
        "...0222bbb5bbhiiiihbbb5b82220...",
        "..0242228bbbhiiiiiihbbbb242220..",
        ".0144422188hiiijjiiih8814442210.",
        ".01242221bbhihhhhhhihbb12422210.",
        ".01221111bbhijkkkljihbb12111210.",
        "..0111111bbhijkkkljihbbb111110..",
        "...01111bbbhhhhhhhhhh88bb1110...",
        "....008bbb88hhijjihh88888880....",
        "......08b8888hhhhhh88888880.....",
        "......08888888hhhh888888880.....",
        "......058888888888888888880.....",
        "......055888888888888888880.....",
        ".......0555558000008888550......",
        "........000000.....000000.......",
    ],
};

/// Sparky.
static SPRITE_PLAYER_SPARKY: SpriteDef = SpriteDef {
    n: 32,
    palette: &[0x281512, 0xFFF3A8, 0xFFD84A, 0x6FE6DA, 0x156E72, 0xFFFFFF, 0x27B3AE, 0xF8FFFC, 0xE9FBF5, 0x5C6E7A, 0x2F3B45, 0x9FD8CF, 0xFF8FA3, 0xFF6F7F, 0x3A2014, 0xC98A1E],
    rows: &[
        "................00000...........",
        "........00000000012000000.......",
        ".......0333334001204444440......",
        "......033333302552200666440.....",
        ".....03333300212220666666640....",
        "....0433333333020666666666640...",
        "...044633377702088888866666440..",
        "..0046667777707788888886666640..",
        ".025226677770777888008886662520.",
        ".022226688555088885500888442220.",
        ".0999aab885550088055000884a999a0",
        ".0999aab880000088000000884a999a0",
        ".0a9aaabcccc050880000ccc84aa9aa0",
        "..0aaa6cccccc0888800ccccc44aaa0.",
        "...0466cccccc5500000ccccc44440..",
        "...04466cccc88dddd888ccc44440...",
        "....0466666888000088886444440...",
        ".....04666666effffe666644440....",
        ".....0244666effffffe66664440....",
        "....0222444eeff22ffee44444440...",
        "....0223466efeeeeeefe66644440...",
        "....0222466ef255512fe66642240...",
        ".....022466ef255512fe4664240....",
        "......04466eeeeeeeeee444440.....",
        ".......00464eff22ffe444400......",
        "........04444effffe444440.......",
        ".......0aa4444eeee44444440......",
        "......0a99944444444444444a0.....",
        "......0a9999444000444444aa0.....",
        "......0aaaaaaa40.04444aaaa0.....",
        ".......0aaaaaa0...0aaaaaa0......",
        "........000000.....000000.......",
    ],
};

/// Welder.
static SPRITE_PLAYER_WELDER: SpriteDef = SpriteDef {
    n: 32,
    palette: &[0x281512, 0x3F4A57, 0xE8A22E, 0xA86A16, 0xC1CDDA, 0x7C8B9B, 0xFFF0B0, 0x25A6BC, 0x9BF2FF, 0x102E3A, 0x8E2B45, 0xFF8095, 0xD94B60, 0xFFF4E8, 0xFFE4D2, 0xFFFFFF, 0xD5A08E, 0xFF8FA3, 0x3A2014, 0xC9501F, 0xFF8A2E, 0xFFF3B0, 0xFFC24A, 0xFFC857],
    rows: &[
        ".......001111111111111110.......",
        "......02234444444555555220......",
        ".....0226237888877799922620.....",
        ".....0222237888877789922220.....",
        ".....032233999999999993223a0....",
        "....0ab333599999999999533cca0...",
        "...0aabbb11111111111111ccccaa0..",
        "...0accbddddddddeeeeeeeccccca0..",
        "...0acccddd00dddeeeeeeeecccca0..",
        "..011cccee0f00eeeeeeeeeeecc110..",
        ".01411cge0fff00eeeeeeeeeea11410.",
        ".04441cge00f000eeee0eeeeea14440.",
        ".01411cge000000ee00000eeea11410.",
        "..011ccchhhh0feee0eeehhheaa110..",
        "...0acchhhhhh0eee00ehhhhhaaaa0..",
        "...0accchhhhee000eeeehhhaaaaa0..",
        "...0aaccccceeeiiiieeeecaaaaa0...",
        "....0accccccciiiiiiccccaaaaa0...",
        "....0aaccccciijjjjiiccccaaa0....",
        "...0a22aacciijjkkjjiicccaaaa0...",
        "...0a2baaaaijiiiiiijiaaacaaa0...",
        "...0a22acccijklllkkjicccca2a0...",
        "....022acccijklllmkjicccca20....",
        ".....02acc3ijiiiiiiji3ccca0.....",
        "......0ac3n3ijjmmjji33naca0.....",
        ".......0aa3aaijjjjiaa3aaa0......",
        ".......0aaaaaaiiiiaaaaaaa0......",
        "......015aaaaaaaaaaaaaaaaa0.....",
        "......0155aaaaaaaaaaaaaa110.....",
        "......0111111aa000aaaa11110.....",
        ".......01111110...01111110......",
        "........000000.....000000.......",
    ],
};

/// Stoker.
static SPRITE_PLAYER_STOKER: SpriteDef = SpriteDef {
    n: 32,
    palette: &[0x281512, 0xE4F6EC, 0xFFE9B0, 0xF2C26E, 0xFFFFFF, 0x8A5A24, 0x62C79B, 0x17493C, 0x2E8A68, 0xC98F45, 0xA8C4A8, 0xF6FFF0, 0xE4F4DC, 0xFF8FA3, 0x3A2014, 0xB8431C, 0xFFF0A8, 0xFF7A2E, 0xFFB03B, 0x8F5B34],
    rows: &[
        ".................00000000111110.",
        "................0222233311411110",
        "........000000005333333314441110",
        ".......066666777755555551141110.",
        "......066666668885339999711100..",
        ".....06666666668853399998870....",
        "....076666666aaaa333399988870...",
        "...0778666bbbbccc3333999988770..",
        "...07888bbbbbbbbcc999999888870..",
        "..055888bbbbbbbbcccccccc888550..",
        ".059558accbbbbccccccccccc755950.",
        ".099958ac000000cc000000cc759990.",
        ".059558ac004000cc004000cc755950.",
        "..05588adddd000cc0000dddc77550..",
        "...0788dddddd0cccc00ddddd77770..",
        "...0788ddddddc0ccc0cddddd77770..",
        "...07788ddddcc00000ccddd77770...",
        "....0788888ccceeeecccc8777770...",
        "...0997888888effffe8888877770...",
        "..0999777888effffffe8888777790..",
        "..099678777efffghfffe777877990..",
        "..099978888efeeeeeefe888887990..",
        "..099978888efhgggihfe888887990..",
        "...09978888efeeeeeefe88888790...",
        "....0778888eefhiihfee7888870....",
        ".....0078877eefhhfee7777770.....",
        "......0777777eeeeee77777770.....",
        "......09777777eeee777777770.....",
        "......09j777777777777777770.....",
        "......099977777000777777790.....",
        ".......09999970...07779990......",
        "........000000.....000000.......",
    ],
};

/// Slag.
static SPRITE_ENEMY_SLAG: SpriteDef = SpriteDef {
    n: 26,
    palette: &[0x281512, 0x9C5636, 0xC9805A, 0xEBB68F, 0xFFF7E8, 0x4B2718, 0xFF7F92],
    rows: &[
        "..........................",
        "..........................",
        "..........................",
        "....................0.....",
        ".....00...000000...010....",
        "....0110001111110001110...",
        "...011222222111111111110..",
        "..0112323322211111111110..",
        "..0123224442221044011110..",
        "..022304444402044440550...",
        "...022444004404004440550..",
        "..0220440400400400440550..",
        "..0120440000400000440510..",
        "..0110440000400000400110..",
        "..0111044004010004005110..",
        "..0115004440011000011510..",
        "..0111514000000004111510..",
        "...011114000000004055550..",
        "...01111006666660005550...",
        "..0111110066666600055550..",
        ".011111150066660005555550.",
        ".011111155555555555555550.",
        ".011111150555555055555550.",
        "..0111110055555500555550..",
        "...01110..055550..05550...",
        "....000....0550....000....",
    ],
};

/// Cinder.
static SPRITE_ENEMY_CINDER: SpriteDef = SpriteDef {
    n: 24,
    palette: &[0x281512, 0xFF9A3C, 0xFFD166, 0xFFF6C8, 0xF08A45, 0xC9552B, 0xFFFFFF, 0xFFF7E8, 0x7A2D1C, 0xFF7F92],
    rows: &[
        "...........010..........",
        "........0..0120.0.......",
        ".......01001120010......",
        ".......01121322110......",
        ".......01122332110......",
        "......011223332110......",
        "......0112222322100.....",
        ".....044444445555500....",
        "....0044444444550000....",
        "...040000044400005550...",
        "...044060004406600550...",
        "..05440660044066005550..",
        ".0555500000550000055550.",
        "055555000605500060555550",
        "555555500055550005555555",
        "555555555077777555555555",
        "055555555879998555555550",
        ".0555555810999188885550.",
        "..00555581333218888800..",
        "....0555812322188880....",
        ".....05888122188880.....",
        "......088888888880......",
        ".......0088888800.......",
        ".........000000.........",
    ],
};

/// Spark.
static SPRITE_ENEMY_SPARK: SpriteDef = SpriteDef {
    n: 18,
    palette: &[0x281512, 0xF2B33D, 0xFFE27A, 0xFFFBD6, 0xFFFFFF, 0xFF8FA3],
    rows: &[
        ".........0........",
        "........010.......",
        "..0....01110...0..",
        ".0100001111000010.",
        ".0111112222111110.",
        "..01123333222110..",
        "..01233333322210..",
        "..02330333302220..",
        "001230003300022100",
        "111230403304022111",
        "001223030030222100",
        "..02223050522220..",
        "..01222200222210..",
        "..01122222222110..",
        ".0111112222111110.",
        ".0100001111000010.",
        "..0....01110...0..",
        "........010.......",
    ],
};

/// Brute.
static SPRITE_ENEMY_BRUTE: SpriteDef = SpriteDef {
    n: 38,
    palette: &[0x281512, 0x8F3A3D, 0xC25E54, 0x4F2026, 0xFFF7E8, 0xFF7A2E, 0xFFF1DC, 0xFFD166, 0xFF7F92, 0x93A6AE, 0x5E6E78, 0xDCE8EC, 0x2E343B],
    rows: &[
        "......................................",
        "......................................",
        "......................................",
        "................000000................",
        ".............000111111000.............",
        "............022221111111100...........",
        "...........03222221111111130..........",
        "..........0332222221111133330.........",
        ".........000333322111133330030........",
        ".........01100333311333300110.........",
        ".........01111003311330011110.........",
        "........0211144000110044011110........",
        ".......022214440001104444011110.......",
        "......02222144000011000040111110......",
        ".....0122222044000110004001111510.....",
        ".....0152220200001000000011015110.....",
        ".....0115126222211111111116015110.....",
        "....011115160104444444440160571110....",
        "....011157160004444444440060151110....",
        "....011151666088888888888666115110....",
        "....011175666004444844480666111110....",
        "...091111561110444404440011611111a0...",
        "..09b11111111111111111111111111119a0..",
        ".09bbb11111cabaaaaabaaaaabac1111999a0.",
        ".09bbb1111ca9b99999baaaaabaac331999aa0",
        ".099cb1111cccccccccccccccccac33339caa0",
        ".099999111caaaaaaaaaaaaaaaaac333339aa0",
        ".0acc99911cccccccccccccccccac333333aa0",
        ".0aa9ccca1caabaaaaabaaaaabaac3333333a0",
        "..0aaaaaaaccaaaaaaaaaaaaaaac333333330.",
        "...0aaaaa00cccccccccccccccc003333330..",
        "....0aaa0..0033333333333300..033330...",
        ".....000.....003333333300.....0000....",
        "...............00000000...............",
        "......................................",
        "......................................",
        "......................................",
        "......................................",
    ],
};

/// Molten.
static SPRITE_ENEMY_MOLTEN: SpriteDef = SpriteDef {
    n: 28,
    palette: &[0x281512, 0xE0612A, 0xFF9548, 0xFFE27A, 0xFFC98A, 0xFFFFFF, 0x3A120C, 0xFFB03B, 0x8F3316, 0xFFFBD6],
    rows: &[
        "..............0.............",
        ".............010..0.........",
        "..........0..0120010........",
        ".........01001122110........",
        ".........01121322110........",
        "........011122322210........",
        "........0111111112110.......",
        ".......01111111111110.......",
        "......0444221111111110......",
        ".....044444221111111110.....",
        "....02440002221110001110....",
        "...0222000000220000001110...",
        "...0222055002221555001110...",
        "..012220550022210500011110..",
        "..011220000566660005011110..",
        "..011122000677776000111110..",
        "..011112286773377681111110..",
        "..011111886739937688111110..",
        "...0111187777337777811110...",
        "...0111877797777377788110...",
        "....011877399993937788880...",
        "...01118773399399977888880..",
        "..011111877333339778888880..",
        "..011111887733337788888880..",
        "...0111108877777788088880...",
        "....0110.0088888800.0880....",
        ".....00....008800....00.....",
        ".............00.............",
    ],
};

/// Shield.
static SPRITE_ENEMY_SHIELD: SpriteDef = SpriteDef {
    n: 28,
    palette: &[0x281512, 0x303B47, 0x68798A, 0x9FB2C2, 0x1D262E, 0xFFD166, 0xFFF3B0, 0x34404C, 0xE6F0F6, 0xC97B4A, 0x8F5330],
    rows: &[
        "............................",
        "...........0.....0..........",
        "..........010000010.........",
        "........001112221100........",
        ".......02211122211120.......",
        "......0331111121111220......",
        ".....033333333222222220.....",
        "....03333333333222222220....",
        "...0333222222332222222220...",
        "...0333334222442224422220...",
        "..022333456524426554411110..",
        "..022223445544445544411110..",
        "..022222244444444444111110..",
        ".07222444444444444444441110.",
        "0732243433333333333343341110",
        "7332424843333333333484324111",
        "7332422422232222222141124111",
        "7333422222333222222111124111",
        "0733422223332222229111124110",
        ".07742243332222222214112410.",
        "..004248432222222224841240..",
        "...04234999a24422221411240..",
        "...04223999aa4822221111440..",
        "....04222aaa2222222111440...",
        ".....0444444444444444440....",
        "......00000000000000000.....",
        "............................",
        "............................",
    ],
};

/// Splitter.
static SPRITE_ENEMY_SPLITTER: SpriteDef = SpriteDef {
    n: 28,
    palette: &[0x281512, 0x8454BA, 0xFFD0EC, 0xFF8FCB, 0xFFFFFF, 0xB58BE0, 0xE4CAFF, 0x3F2366],
    rows: &[
        "............................",
        "............................",
        ".......00..........00.......",
        "......0110.....0..0110......",
        ".....011110000020011110.....",
        "....01111111112321111110....",
        "....01111111440211111110....",
        ".....015555544001111110.....",
        ".....056665544001111110.....",
        "....05660005004011400710....",
        "...0556444002001144400710...",
        "...0555444005232104000710...",
        "..015550000055232000001110..",
        "..011550004055224000401110..",
        "..011155000552332100011110..",
        "..011115555233211111111110..",
        "..011111111341111111111110..",
        "..011111110230110111111110..",
        "...0117711100300777777110...",
        "...0177771177232777777770...",
        "..011177177777242777777770..",
        ".01111117777773277777777770.",
        ".01111117777773277777777770.",
        "..011111777773277777777770..",
        "...0111000077327700007770...",
        "....000....077770....000....",
        "............0000............",
        "............................",
    ],
};

/// Ember.
static SPRITE_ENEMY_EMBER: SpriteDef = SpriteDef {
    n: 26,
    palette: &[0x281512, 0x8FF5D2, 0xD0FFEE, 0xFFFFFF, 0x2A8C70, 0x5FD0AC, 0xB8FFE0, 0xFF9FB0, 0x123F34],
    rows: &[
        "...........0100...........",
        "..........011110..........",
        ".........01123110.........",
        "........0112232110........",
        "........0122333210........",
        "........0123333210........",
        "........0112332110........",
        ".......044112211440.......",
        "......04456111165440......",
        ".....0445555555555440.....",
        "....044444444444444440....",
        "....054044044440400440....",
        "...05504004044040440440...",
        "...05577444444444477440...",
        "..0557777440444047777440..",
        ".044557755550005447744440.",
        "04444455555111155444444440",
        "04444444551222215544444440",
        "04444445512333221554444440",
        ".044444551233322155844440.",
        "..0444455112222115588880..",
        "...044445511111155888880..",
        "...044448551111558888880..",
        "....0444885555558888880...",
        ".....04488888888888880....",
        "......044888888888880.....",
    ],
};

/// Furnace Heart.
static SPRITE_BOSS: SpriteDef = SpriteDef {
    n: 56,
    palette: &[0x281512, 0xB82A18, 0xFF5A24, 0xFFD166, 0x8A5A24, 0xFF9A3C, 0xC98F45, 0x1C0E0E, 0x8E4A44, 0x5A2C2C, 0xF2C26E, 0x3D2222, 0xFFFFFF, 0x241212, 0xFFF6D8],
    rows: &[
        "..........................0.............................",
        ".........................010......0.....................",
        ".................0.......010.....010....................",
        "...............0010.....01110...0110....0...............",
        "............0.020110....01210..011110..02000............",
        "...........0200202110..0112110.012110.0220120...........",
        "...........0223222120..0122210012211100223220...........",
        "...........0423321122001122511122221100233240...........",
        "..........046233361222052225511225211162333660..........",
        ".........04623333262221552255322552114633332640.........",
        ".........044623326422225523553225522246633266410........",
        "..........0446666422225555335335555225446664410.........",
        "..........0744444725555899999999955555244444710.........",
        "..........079989972888889999999999999529998970..........",
        "..........079899788888899997799999999997998970..........",
        "..........07988888889999997a779999999999998970..........",
        "..........088888887788899977779999997799999890..........",
        ".........088888887a77888899779999997a7799999970.........",
        ".........08888878777788888999999999777799799970.........",
        ".........08888797777888882222229999977779779990.........",
        "........0888878899777777222222227777779988799990........",
        "........0888799988999777225225227779998899979990........",
        ".......088877877998899972555555279998899777779990.......",
        "......08887a777bb7798899223333329988977bbb77779990......",
        "......08887777b77222778892233329887722277bb7779990......",
        ".....08888877b7725555527882232887755555277bb7799990.....",
        ".....08888877b72ccc005527b7222b77cccc355277b7799990.....",
        ".....0988877b725ccc0003527bb2bb75cccc033527bb779990.....",
        "....09998877b7253300003527bbbbb753000033527bb7799990....",
        "....09999977b7253300003527bbbbb753000033527bb7792990....",
        "....09927777bb72553005527bbbbbb775500355277bb7729990....",
        "....09972777bb77255555277bbbbbbb7755555277bbb7277990....",
        "....09977377bbb772222277bbbbbbbbb77222277bbbb7237990....",
        "....09997277bbbbb77777bbbbbbbbbbbbb7777bbbbbb7729990....",
        "....09992977bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb7729990....",
        "....09992977bbb777777777777777777777777777bbb7799990....",
        ".....0999377bb77788879785888788859787788877bb779990.....",
        ".....0999927b7771888197858885888597811888777b779990.....",
        ".....09d9977b7711181197533833383597811181177b779990.....",
        "......0dd977b7711181297333833383397821181177b77990......",
        "......0dd97777711112297333333333397222111177777dd0......",
        ".......0dd77777111222973eeeeeeee397222211177777d0.......",
        "........0dd77771112229753eeeeee359722221117777d0........",
        "........0dd7777111822972558eee855978221811777770........",
        ".........0dd7771118129722285e582297821181177770.........",
        "..........0dd771188819782888588829781188817770..........",
        "...........0dd7711111221111221111222111117770...........",
        "............00d77777252277252277255227777700............",
        "..............0dd7775552775552772552277770..............",
        ".............0000ddd555277555277255227700000............",
        "............0777770d2222772222772522200777770...........",
        "...........077a99770222ddd2222ddd2220077a99770..........",
        "...........0799999700200000220000020.079999970..........",
        "...........077999770.0.....00.....0..077999770..........",
        "............0777770...................0777770...........",
        ".............00000.....................00000............",
    ],
};
/// The chosen robot, drawn at any size (world units).
pub fn player(character: Character) -> &'static SpriteDef {
    match character {
        Character::Apprentice => &SPRITE_PLAYER_APPRENTICE,
        Character::Rigger => &SPRITE_PLAYER_RIGGER,
        Character::Sparky => &SPRITE_PLAYER_SPARKY,
        Character::Welder => &SPRITE_PLAYER_WELDER,
        Character::Stoker => &SPRITE_PLAYER_STOKER,
    }
}

/// The sprite for an enemy kind.
pub fn enemy(kind: EnemyKind) -> &'static SpriteDef {
    match kind {
        EnemyKind::Slag => &SPRITE_ENEMY_SLAG,
        EnemyKind::Cinder => &SPRITE_ENEMY_CINDER,
        EnemyKind::Spark => &SPRITE_ENEMY_SPARK,
        EnemyKind::Brute => &SPRITE_ENEMY_BRUTE,
        EnemyKind::Molten => &SPRITE_ENEMY_MOLTEN,
        EnemyKind::Shield => &SPRITE_ENEMY_SHIELD,
        EnemyKind::Splitter => &SPRITE_ENEMY_SPLITTER,
        EnemyKind::Ember => &SPRITE_ENEMY_EMBER,
        EnemyKind::Boss => &SPRITE_BOSS,
    }
}

struct Cache {
    apprentice: ffi::Texture2D,
    rigger: ffi::Texture2D,
    sparky: ffi::Texture2D,
    welder: ffi::Texture2D,
    stoker: ffi::Texture2D,
    slag: ffi::Texture2D,
    cinder: ffi::Texture2D,
    spark: ffi::Texture2D,
    brute: ffi::Texture2D,
    molten: ffi::Texture2D,
    shield: ffi::Texture2D,
    splitter: ffi::Texture2D,
    ember: ffi::Texture2D,
    boss: ffi::Texture2D,
    weapons: [ffi::Texture2D; WEAPON_SPRITES.len()],
}

thread_local! {
    static CACHE: OnceCell<Cache> = const { OnceCell::new() };
}

fn rasterise(def: &SpriteDef) -> ffi::Texture2D {
    let n = def.n as i32;
    unsafe {
        let mut image = ffi::GenImageColor(n, n, Color { r: 0, g: 0, b: 0, a: 0 });
        let chips: Vec<Color> = def.palette.iter().copied().map(rgb).collect();
        for (y, row) in def.rows.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                if ch == b'.' { continue; }
                let idx = if ch.is_ascii_digit() {
                    (ch - b'0') as usize
                } else {
                    (ch - b'a' + 10) as usize
                };
                if let Some(color) = chips.get(idx).copied() {
                    ffi::ImageDrawPixel(&mut image, x as i32, y as i32, color);
                }
            }
        }
        let texture = ffi::LoadTextureFromImage(image);
        ffi::UnloadImage(image);
        ffi::SetTextureFilter(texture, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32);
        texture
    }
}

fn texture(def: &SpriteDef) -> ffi::Texture2D {
    CACHE.with(|cell| {
        let c = cell.get_or_init(|| Cache {
            apprentice: rasterise(&SPRITE_PLAYER_APPRENTICE),
            rigger: rasterise(&SPRITE_PLAYER_RIGGER),
            sparky: rasterise(&SPRITE_PLAYER_SPARKY),
            welder: rasterise(&SPRITE_PLAYER_WELDER),
            stoker: rasterise(&SPRITE_PLAYER_STOKER),
            slag: rasterise(&SPRITE_ENEMY_SLAG),
            cinder: rasterise(&SPRITE_ENEMY_CINDER),
            spark: rasterise(&SPRITE_ENEMY_SPARK),
            brute: rasterise(&SPRITE_ENEMY_BRUTE),
            molten: rasterise(&SPRITE_ENEMY_MOLTEN),
            shield: rasterise(&SPRITE_ENEMY_SHIELD),
            splitter: rasterise(&SPRITE_ENEMY_SPLITTER),
            ember: rasterise(&SPRITE_ENEMY_EMBER),
            boss: rasterise(&SPRITE_BOSS),
            weapons: std::array::from_fn(|i| rasterise(WEAPON_SPRITES[i])),
        });
        if let Some(i) = WEAPON_SPRITES.iter().position(|w| std::ptr::eq(*w, def)) {
            return c.weapons[i];
        }
        if std::ptr::eq(def, &SPRITE_PLAYER_APPRENTICE) { c.apprentice }
        else if std::ptr::eq(def, &SPRITE_PLAYER_RIGGER) { c.rigger }
        else if std::ptr::eq(def, &SPRITE_PLAYER_SPARKY) { c.sparky }
        else if std::ptr::eq(def, &SPRITE_PLAYER_WELDER) { c.welder }
        else if std::ptr::eq(def, &SPRITE_PLAYER_STOKER) { c.stoker }
        else if std::ptr::eq(def, &SPRITE_ENEMY_SLAG) { c.slag }
        else if std::ptr::eq(def, &SPRITE_ENEMY_CINDER) { c.cinder }
        else if std::ptr::eq(def, &SPRITE_ENEMY_SPARK) { c.spark }
        else if std::ptr::eq(def, &SPRITE_ENEMY_BRUTE) { c.brute }
        else if std::ptr::eq(def, &SPRITE_ENEMY_MOLTEN) { c.molten }
        else if std::ptr::eq(def, &SPRITE_ENEMY_SHIELD) { c.shield }
        else if std::ptr::eq(def, &SPRITE_ENEMY_SPLITTER) { c.splitter }
        else if std::ptr::eq(def, &SPRITE_ENEMY_EMBER) { c.ember }
        else if std::ptr::eq(def, &SPRITE_BOSS) { c.boss }
        else { c.slag }
    })
}

/// Draws a sprite centred on (x, y), turned `degrees` clockwise around its
/// centre, at the given world diameter. Weapon icons use this to hover and
/// aim around the robot.
pub fn draw_rot(def: &SpriteDef, x: f32, y: f32, diameter: f32, degrees: f32, tint: Color) {
    if diameter <= 0.0 { return; }
    let tex = texture(def);
    let n = def.n as f32;
    let source = Rectangle { x: 0.0, y: 0.0, width: n, height: n };
    let dest = Rectangle { x, y, width: diameter, height: diameter };
    let origin = Vector2 { x: diameter / 2.0, y: diameter / 2.0 };
    unsafe { ffi::DrawTexturePro(tex, source, dest, origin, degrees, tint) };
}

/// Draws a sprite centred on (x, y) with the given world diameter, tinted.
/// `flash` overlays white so a hit reads clearly.
pub fn draw(def: &SpriteDef, x: f32, y: f32, diameter: f32, tint: Color, flash: f32) {
    if diameter <= 0.0 { return; }
    let tex = texture(def);
    let scale = diameter / def.n as f32;
    let (w, h) = (def.n as f32 * scale, def.n as f32 * scale);
    unsafe {
        ffi::DrawTextureEx(tex, v(x - w / 2.0, y - h / 2.0), 0.0, scale, tint);
        if flash > 0.0 {
            let a = (flash.clamp(0.0, 1.0) * 0.8 * 255.0) as u8;
            ffi::DrawCircleV(v(x, y), diameter * 0.5, Color { r: 255, g: 255, b: 255, a });
        }
    }
}
