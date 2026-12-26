//! Given names and whose they usually are, put together by hand for this project.
//!
//! These lists hold names that hardly anybody would hesitate about, and those that women and men share, so
//! that no rule can be wrong about them. What they do not know is looked up in two longer lists, which are
//! free for everybody (see `data/first-names`) but old, and so are only asked second. A name that is
//! missing there as well costs little: its owner gets a voice that stands apart from the others.

/// Names that only women have, and names that only men have, one in each line.
const LONGER_LISTS: [&str; 2] =
    [include_str!("../../data/first-names/women.txt"), include_str!("../../data/first-names/men.txt")];

/// Women's names in European languages.
const FEMALE: &str = "\
    abigail ada adele adriana agatha agnes aileen aisha alana alexandra alice alicia alina alison alma \
    amanda amber amelia amelie amira amy ananya anastasia andrea angela angelica angelina anita ann anna \
    annabel anne annette annie antonia anya april aria ariana astrid aurora ava barbara beatrice beatrix \
    bella bertha bianca bonnie brenda bridget brigitte camilla carla carmen carol carolina caroline \
    cassandra catherine cecilia celeste celia charlotte chloe christina christine cindy claire clara \
    clarice claudia clementine coraline cordelia cynthia daisy daniela daphne deborah delphine denise \
    desdemona diana divya dolores donna dora doris dorothy edith edna eileen elaine eleanor elena eliza \
    elizabeth ella ellen elodie eloise elowen elsa elsie emilia emily emma erica erika esmeralda estelle \
    esther eva eve evelyn fatima faye felicia fiona fleur flora florence freya frida gabriela gemma \
    genevieve georgia gertrude gina giselle giulia gloria grace greta guinevere gwen gwendolyn gwyneth \
    hannah harriet hazel heather heidi helen helena henrietta hermione hilda holly honora ida ilse imogen \
    ines inga ingrid iona irene iris irma isabel isabella isadora isla isolde ivy jane janet janice jasmine \
    jennifer jenny jessica joan joanna jocelyn josephine joyce judith judy julia juliana julie juliet june \
    juno karen karin katarina kate katherine kathleen katie katja katrina katya kavya kiera kirsten kirsty \
    kristina ksenia lara laura lauren layla leila lena leona leonie lilith lily linda linnea lisa liv liza \
    lola lorraine lottie louisa louise lucia lucille lucy luna lydia lyra mabel madeleine madison maeve \
    magdalena maggie margaret margarita margot maria marianne marie marina marjorie martha mary matilda \
    matilde maud mavis maya meera megan melanie melinda melissa mia michelle mildred millie mina minerva \
    miranda mireille miriam molly monica monika morgana morwenna nadia nadine nancy naomi natalia natalie \
    natasha nell nerissa niamh nicole nina nisha noelle nora nova octavia odette odile oksana olga olive \
    olivia ophelia ophelie ottilie paige pamela patricia paula pauline pearl penelope penny persephone \
    petra petunia phaedra philippa philomena phoebe pippa polly pooja priscilla priya rachel ramona rebecca \
    regina renata rita roberta romy rosa rosalie rosalina rosalind rosalyn rose rosemary rosie roxanne ruby \
    ruth sabine sabrina sally samantha sandra saoirse sara sarah saskia savannah scarlett selena seraphina \
    serena sharon sheila shirley sienna signe sigrid silvia simone siobhan sofia solveig sonia sonja sophia \
    sophie stella stephanie susan susanna suzanne svetlana sybil sylvia sylvie tabby tabitha talia tamara \
    tamsin tatiana teresa tessa thalia thea theresa thora tiffany tilda tilly tina ursula valentina valerie \
    vanessa vera verity veronica victoria viola violet virginia vivian vivienne wanda wendy wilhelmina \
    winifred xenia yara yasmin yolanda yvaine yvette yvonne zara zelda zoe zoey zora zoya";

/// Men's names in European languages.
const MALE: &str = "\
    aaron abraham adam adrian aidan alan alasdair albert aleksander aleksei alessandro alexander alfred \
    allen ambrose amir anatoly anders andre andreas andrew angus anton antonio archibald arjun arnold \
    arthur augustus axel barry bartholomew basil benedict benjamin bernard bill bjorn bob boris bradley \
    brandon brian bruce bruno byron caleb callum calvin carl carlos casimir caspar caspian cedric cesar \
    charles chester christian christopher clarence claude claudius clifford clive conrad constantine cormac \
    cornelius craig cyril cyrus damian daniel dante dario darius david dean declan dennis derek desmond \
    dick diego dieter dimitri dirk dmitri dominic donald dorian douglas duncan edgar edmund eduardo edward \
    edwin elias elijah eliot elliot emeric emil enrique enzo ephraim eric erich ernest ethan eugene fabian \
    felix ferdinand fergus fernando finn finnian florian francisco frank franz fred frederick friedrich \
    fritz fyodor gabriel gareth garrett gary gavin geoffrey george gerald gerard gideon gilbert giovanni \
    godfrey gordon graham gregory gunnar gunther gustav hamish hans harold harry harvey hassan hector \
    heinrich henri henry herbert herman horace howard hubert hugh hugo humphrey ian igor isaac ivan jack \
    jacob james jan jason jasper javier jeffrey jeremy jerome jim joachim joaquin joe joel johann johannes \
    john johnny jonah jonathan jorge jose joseph joshua juan julian julius jurgen karl keith kenneth kevin \
    khalid kieran klaus konrad kurt lachlan lambert lance larry lars laurence lawrence leif leon leonard \
    leonardo leopold liam lionel lorenzo louis lucas lucian lucius ludwig luigi luis lukas luke magnus \
    malachi malcolm manuel marcel marco marcus mario mark markus marshall martin marvin mateo matteo \
    matthew matthias maurice maxim maximilian michael miguel mikhail miles milo mortimer nathan nathaniel \
    neil nicholas nigel nikolai nikolas noah norman odin olaf oliver omar orion orlando oscar osric oswald \
    otto owen pablo patrick paul pedro percival percy peter philip pierre quentin rafael rahul ralph \
    randolph raoul raphael raymond reginald rhys richard robert roberto roderick rodney roger rohan roland \
    rolf roman ronald ronan ross rudolf rufus rupert russell samuel santiago seamus sebastian sergei seth \
    seymour sigmund silas simon solomon soren stanley stefan stephen steve steven stuart sven sylvester \
    tadeusz tariq thaddeus theo theodore thomas timothy tobias tom trevor tristan ulrich ulysses valentin \
    vasily vernon victor vikram viktor vincent vladimir walter warren wayne wilfred wilhelm william winston \
    wolfgang xavier yusuf zachary";

/// Women's names in Japanese, as they are written in Latin letters. Names in -ko have a rule.
const FEMALE_JAPANESE: &str = "\
    ai aika aiko aina airi akane akari akemi ami anju anzu arisa asuka atsumi aya ayaka ayame ayana \
    ayane ayano ayumi azusa chie chiharu chihaya chika chinatsu chitose chiyo chizuru eri erina fumika \
    fuuka hana hanae hanami haruhi haruka haruna hatsune hazuki hikari himari hina hitomi homura honami \
    honoka ichigo izumi kaede kaguya kaho kana kanade kanae kanna kanon kaori kasumi kaya kayo kazuha \
    kikyou kiyomi koharu konomi kotomi kotone kotori koyuki kumi kurumi kyouka madoka mai maika maki \
    mami mana manami mao mari marika mariya mashiro mayu mayumi mayuri megumi mei meiko mika miki miku \
    minako minami mio misaki misato mitsuki miu miwa miyabi miyo miyu miyuki miyuu mizuki moe moeka \
    momiji momo momoka motoka nagisa nana nanaka nanako nanami nanase narumi natsuki natsumi nene noa \
    nodoka nonoka nozomi reika reina rena rie rika riko rina rio risa ruka ruri saki sakura sakuya saori \
    satomi satsuki saya sayaka sayo sayuri seira serika shiho shiina shiori shizuka shizuku shizune \
    sumire suzu suzuka suzume tomoe tomoka tomoyo touka tsubaki tsubame tsumugi ume umi urara wakaba \
    wakana yayoi yui yuina yuka yukari yukina yumi yumiko yuna yurika yuuka yuuna yuzuki";

/// Men's names in Japanese. The usual endings have a rule.
const MALE_JAPANESE: &str = "\
    akihiro akio arata atsushi daichi daigo daiki daisuke eiji eita fumio genji goro gorou hajime haruki \
    haruto hayate hayato hideaki hideki hideo hideto hiroaki hiroki hiroshi hiroto hisashi isamu isao \
    jin jirou junpei junya kaito katsuya kazuki kazuma kazunari kazuo kazuya keigo keiji keisuke keita \
    ken kengo kenji kenshin kenta kentarou kento kiyoshi koji kouichi kouji kouki kousuke kouta kyousuke \
    makio mamoru manabu masahiro masaki masao masaru masashi masato masaya michio minoru mitsuo mitsuru \
    motoki naoki naoto naoya noboru nobuo noburu norio osamu raito reiji ren renji rikiya riku rintarou \
    ryota ryou ryouji ryouma ryouta ryuji ryuu ryuuji saburou satoru satoshi seiji shigeo shigeru shin \
    shingo shinji shinya shirou shizuo shogo shou shouji shouta shun shunji shunsuke sosuke soujirou \
    sousuke souta suguru susumu tadashi taichi taiga taiki takahiro takashi takaya takeo takeru takeshi \
    taku takuma takumi takuro takuto takuya taro tarou tatsuo tatsuya teppei tetsuo tetsuya tomoya tooru \
    toru toshio toshiya touma tsutomu tsuyoshi wataru yahiko yamato yasuo yasushi yoichi yoshio youhei \
    youichi youji youta yuji yuta yutaka yuuji yuuki yuusuke yuuta yuuto yuuya yuya";

/// Names that women and men have, and family names that look like given names.
const EITHER: &str = "\
    aki akira akito alex andy angel aoi ariel asahi asami ash ashley asuna aubrey avery ayumu bailey \
    billie blair bobbie brook cameron casey charlie chiaki chihiro chris corey dana darcy devon drew \
    eden elliott ellis emery erin evan finley francis frankie gale harley harper haru hayden hibiki \
    hikaru hinata hiro hiromi hiyori hotaru hunter ibuki indigo iori itsuki jackie jaime jamie jean \
    jesse jessie jo jody jordan jules jun kai kanata kaneko kaoru kazumi kei kelly kendall kerry kim \
    kiyo kohaku kokoro kou kuro kuroko kyou lee leigh leslie lindsay logan lou luca mackenzie mahiro \
    makoto marion masami masumi matsuri max mel micah michiru mikoto minato miyako morgan mutsuki nagi \
    nao natsu natsuo nicky nico nikita niko noel pat peyton phoenix quinn reagan reese rei remy riley \
    rin ritsu robbie robin rory rowan rui ryan ryo sage sam sasha sena setsuna shane shannon shawn \
    shelby shiki shinobu shion shiro shizuru sidney sky skyler sora spencer stacy storm subaru suzuki \
    sydney tamaki taylor terry teru tomo tomoki tomomi toni tony toya tracy tsubasa tsukasa tyler val \
    whitney winter wren yoshi yoshimi yu yuki yukio yuri yuu yuuhi yuuri yuzu";

/// Whose name it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// A woman's.
    Woman,
    /// A man's.
    Man,
    /// Both have it.
    Either,
}

/// Looks a name up. What stands in more than one list is anybody's.
pub fn look_up(name: &str) -> Option<Whose> {
    let stands_in = |list: &str| list.split(' ').any(|known| known == name);
    let woman = stands_in(FEMALE) || stands_in(FEMALE_JAPANESE);
    let man = stands_in(MALE) || stands_in(MALE_JAPANESE);
    match (woman, man) {
        _ if stands_in(EITHER) => Some(Whose::Either),
        (true, true) => Some(Whose::Either),
        (true, false) => Some(Whose::Woman),
        (false, true) => Some(Whose::Man),
        (false, false) => {
            let whose = [Whose::Woman, Whose::Man];
            let mut lists = LONGER_LISTS.iter().zip(whose);
            lists.find(|(list, _)| list.lines().any(|known| known == name)).map(|(_, whose)| whose)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_games_like_are_known() {
        for name in ["sylvie", "juno", "tamsin", "iris", "mirelle", "violette"] {
            assert_eq!(look_up(name), Some(Whose::Woman), "{name}");
        }
        for name in ["casimir", "tobias", "siegfried", "ezekiel", "dmitri"] {
            assert_eq!(look_up(name), Some(Whose::Man), "{name}");
        }
    }

    #[test]
    fn nobody_is_sure_about_names_that_women_and_men_share() {
        for name in ["wren", "robin", "alex", "yuki"] {
            assert_eq!(look_up(name), Some(Whose::Either), "{name}");
        }
        assert_eq!(look_up("harrow"), None);
    }

    #[test]
    fn no_name_stands_in_both_longer_lists() {
        let [women, men] = LONGER_LISTS;
        assert_eq!(women.lines().find(|name| men.lines().any(|known| known == *name)), None);
    }
}
