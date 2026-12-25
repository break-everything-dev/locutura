//! Given names and whose they usually are, put together by hand for this project.
//!
//! The lists are short on purpose. They hold names that hardly anybody would hesitate about, and those that
//! women and men share, so that no rule can be wrong about them. A name that is missing costs little: its
//! owner gets a voice that stands apart from the others.

/// Women's names in European languages.
const FEMALE: &str = "\
    abigail ada adele adriana agatha agnes aileen aisha alana alexandra alice alicia alina alison alma \
    amanda amber amelia amelie amy anastasia andrea angela angelica angelina anita ann anna annabel anne \
    annette annie antonia april aria ariana astrid aurora ava barbara beatrice bella bertha bianca \
    bonnie brenda bridget brigitte camilla carla carmen carol carolina caroline cassandra catherine \
    cecilia celeste celia charlotte chloe christina christine cindy claire clara clarice claudia \
    clementine cordelia cynthia daisy daniela daphne deborah denise diana dolores donna dora doris \
    dorothy edith edna eileen elaine eleanor elena eliza elizabeth ella ellen eloise elsa elsie emilia \
    emily emma erica erika esmeralda estelle esther eva eve evelyn faye felicia fiona flora florence \
    freya frida gabriela gemma georgia gertrude gina giulia gloria grace greta gwen gwendolyn hannah \
    harriet hazel heather heidi helen helena henrietta hermione hilda holly ida ines inga ingrid irene \
    iris irma isabel isabella isolde ivy jane janet janice jasmine jennifer jenny jessica joan joanna \
    josephine joyce judith judy julia juliana julie juliet june karen karin katarina kate katherine \
    kathleen katie katja katrina kirsten kristina lara laura lauren lena leona lily linda lisa liza lola \
    lorraine louisa louise lucia lucille lucy lydia mabel madeleine madison magdalena maggie margaret \
    margarita margot maria marianne marie marina marjorie martha mary matilda maud maya megan melanie \
    melinda melissa mia michelle mildred millie mina minerva miranda miriam molly monica monika morgana \
    nadia nancy naomi natalia natalie natasha nicole nina nora octavia olga olive olivia ophelia paige \
    pamela patricia paula pauline penelope penny petra petunia philippa phoebe polly priscilla rachel \
    ramona rebecca regina renata rita roberta rosa rosalie rosalind rose rosemary rosie roxanne ruby \
    ruth sabrina sally samantha sandra sara sarah savannah scarlett selena serena sharon sheila shirley \
    silvia simone sofia sonia sonja sophia sophie stella stephanie susan susanna suzanne svetlana sybil \
    sylvia tabitha tamara tatiana teresa tessa thea theresa tiffany tina ursula valentina valerie \
    vanessa vera veronica victoria viola violet virginia vivian wanda wendy wilhelmina winifred yolanda \
    yvette yvonne zelda zoe";

/// Men's names in European languages.
const MALE: &str = "\
    aaron abraham adam adrian aidan alan albert alessandro alexander alfred allen ambrose anders andre \
    andreas andrew angus anton antonio archibald arnold arthur augustus axel barry bartholomew basil \
    benedict benjamin bernard bill bob boris bradley brandon brian bruce bruno byron caleb calvin carl \
    carlos cedric cesar charles chester christian christopher clarence claude claudius clifford clive \
    conrad constantine cornelius craig cyril damian daniel dante darius david dean dennis derek desmond \
    dick diego dieter dimitri dirk dmitri dominic donald douglas duncan edgar edmund eduardo edward \
    edwin elias elijah elliot emil enrique eric erich ernest ethan eugene fabian felix ferdinand \
    fernando finn francisco frank franz fred frederick friedrich fritz gabriel garrett gary gavin \
    geoffrey george gerald gerard gilbert giovanni godfrey gordon graham gregory gunther gustav hamish \
    hans harold harry harvey hector heinrich henri henry herbert herman horace howard hubert hugh hugo \
    humphrey ian igor isaac ivan jack jacob james jan jason jasper javier jeffrey jeremy jerome jim \
    joachim joe joel johann johannes john johnny jonathan jorge jose joseph joshua juan julian julius \
    jurgen karl keith kenneth kevin klaus konrad kurt lambert lance larry lars laurence lawrence leon \
    leonard leonardo leopold liam lionel lorenzo louis lucas lucius ludwig luigi luis lukas luke magnus \
    malcolm manuel marco marcus mario mark markus marshall martin marvin matthew matthias maurice \
    maximilian michael miguel mikhail miles mortimer nathan nathaniel neil nicholas nigel nikolai noah \
    norman olaf oliver orlando oscar oswald otto owen pablo patrick paul pedro percival percy peter \
    philip pierre quentin ralph randolph raphael raymond reginald richard robert roberto roderick rodney \
    roger roland roman ronald ross rudolf rupert russell samuel sebastian sergei seth seymour sigmund \
    simon solomon stanley stefan stephen steve steven stuart sven sylvester tadeusz theodore thomas \
    timothy tobias tom trevor tristan ulrich ulysses vernon victor vincent vladimir walter warren wayne \
    wilfred wilhelm william winston wolfgang xavier zachary";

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
        (false, false) => None,
    }
}
