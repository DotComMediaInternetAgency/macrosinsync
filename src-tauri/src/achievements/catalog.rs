//! The achievements themselves. A family shares what it counts; each step has
//! its own target, picture and name.

use super::Metric::{self, *};

/// Target, picture and name.
pub type Step = (u64, &'static str, &'static str);

pub struct Family {
    /// Ids are `<key>-<target>`, except the ones in `LEGACY`.
    pub key: &'static str,
    pub title: &'static str,
    pub metric: Metric,
    /// `{}` is the target.
    pub detail: &'static str,
    pub secret: bool,
    pub steps: &'static [Step],
}

/// A one-off with its own condition.
pub struct Single {
    pub id: &'static str,
    pub art: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    pub metric: Metric,
    pub target: u64,
    pub secret: bool,
}

/// Ids from before there were families, so that what was earned stays earned.
#[rustfmt::skip]
pub const LEGACY: &[(&str, u64, &str)] = &[
    ("early", 20, "fun-early"), ("office", 20, "fun-office"), ("lunch", 20, "fun-lunch"),
    ("owl", 10, "fun-owl"), ("monday", 10, "fun-monday"), ("friday", 1, "fun-friday"),
    ("weekend", 5, "fun-weekend"), ("burst", 50, "fun-burst"), ("marathon", 200, "fun-marathon"),
    ("onehit", 500, "fun-onehit"), ("variety", 25, "fun-swiss"), ("comeback", 1, "fun-comeback"),
    ("twotimer", 1, "fun-twotimer"), ("typed", 400_000, "fun-novelist"),
    ("vampire", 1, "fun-vampire"), ("oops", 1, "fun-oops"),
];

const fn family(
    key: &'static str,
    title: &'static str,
    metric: Metric,
    detail: &'static str,
    steps: &'static [Step],
) -> Family {
    Family {
        key,
        title,
        metric,
        detail,
        secret: false,
        steps,
    }
}

const fn hidden(family: Family) -> Family {
    Family {
        secret: true,
        ..family
    }
}

#[rustfmt::skip]
pub const PERSONAL: &[Family] = &[
    family("runs", "Macro runs", Runs, "{} macro runs.", &[
        (1, "👶", "First run"), (10, "🐣", "Hatchling"), (25, "🐥", "Finding your feet"), (50, "🚶", "Off and walking"),
        (100, "🏃", "Getting going"), (250, "🚴", "Pedalling"), (500, "🛵", "Warmed up"), (750, "🏍️", "Revving"),
        (1_000, "🚗", "Power user"), (1_500, "🚕", "Meter running"), (2_000, "🏎️", "Fast lane"), (2_500, "🚄", "Express service"),
        (3_000, "🚁", "Hovering above it all"), (4_000, "🛩️", "Cleared for take-off"), (5_000, "✈️", "Shortcut devotee"),
        (6_000, "🎈", "Rising"), (7_500, "🚀", "Lift-off"), (10_000, "🛰️", "Macro master"), (12_500, "🌙", "Moonshot"),
        (15_000, "🪐", "Ringed wonder"), (20_000, "☄️", "Comet"), (25_000, "⭐", "Keyboard legend"),
        (30_000, "🌟", "Supernova"), (40_000, "🌌", "Galaxy brain"), (50_000, "👑", "Macro immortal"),
    ]),
    family("saved", "Time saved", Saved, "{} hours of typing saved.", &[
        (1, "⏱️", "An hour back"), (2, "🎬", "Movie night"), (3, "🍝", "Slow-cooked sauce"), (5, "📺", "Whole series"),
        (8, "😴", "Full night's sleep"), (10, "🏖️", "A day back"), (15, "🚂", "Long train ride"), (20, "✈️", "Round the world"),
        (25, "🧘", "A silent retreat"), (30, "🏕️", "Long weekend"), (40, "💼", "A working week"), (50, "🌴", "A week back"),
        (75, "⛵", "Sailed away"), (100, "🏝️", "Island time"), (150, "🐢", "Outlived a to-do list"),
    ]),
    family("typed", "Characters typed", Typed, "{} characters typed by macros.", &[
        (280, "🐦", "One tweet's worth"), (1_000, "✉️", "A polite email"), (5_000, "📝", "Essay, handed in"),
        (10_000, "📰", "Feature article"), (25_000, "📄", "White paper"), (50_000, "📓", "Full notebook"),
        (100_000, "📘", "Novella"), (200_000, "📗", "Paperback"), (300_000, "📙", "Sequel"),
        (400_000, "📚", "Novelist"), (600_000, "🖋️", "Prolific"), (1_000_000, "🏛️", "Million-character club"),
        (2_000_000, "📜", "War and Peace-ish"), (3_200_000, "🗿", "Actually War and Peace"),
    ]),
    family("days", "Days used", ActiveDays, "Run macros on {} different days.", &[
        (1, "🌱", "Planted"), (3, "🌿", "Sprouting"), (5, "🍀", "Lucky five"), (7, "🌷", "A week of it"),
        (10, "🌻", "Double digits"), (14, "🪴", "Potted and happy"), (20, "🌵", "Low maintenance"), (25, "🎋", "Growing tall"),
        (30, "🌳", "A month of days"), (40, "🌲", "Evergreen"), (50, "🏡", "Settled in"), (60, "🧱", "Brick by brick"),
        (75, "🏗️", "Under construction"), (90, "🏠", "Quarter keeper"), (100, "💯", "One hundred days"),
        (120, "🏘️", "Neighbourhood"), (140, "🏢", "High rise"), (160, "🏰", "Castle"), (180, "🌉", "Halfway bridge"),
        (200, "🗼", "Tower of habit"), (220, "⛰️", "Mountain"), (240, "🏔️", "Snow line"), (260, "🧗", "A working year"),
        (300, "🦣", "Mammoth"), (365, "🎂", "A whole year of days"),
    ]),
    family("weeks", "Weeks used", ActiveWeeks, "Run macros in {} different weeks.", &[
        (2, "🥚", "Still here"), (4, "📅", "A month of weeks"), (6, "🔁", "Routine"), (8, "⚙️", "Well oiled"),
        (10, "🔟", "Ten weeks in"), (13, "🍂", "One season"), (16, "🧭", "Staying the course"), (20, "🪨", "Solid"),
        (26, "🌗", "Half a year"), (30, "🦉", "Old hand"), (35, "🐘", "Never forgets"), (39, "🤰", "Nine months"),
        (45, "🏁", "Final straight"), (52, "🎉", "Fifty-two up"),
    ]),
    family("months", "Months used", ActiveMonths, "Run macros in {} different months.", &[
        (2, "2️⃣", "Second month"), (3, "3️⃣", "First quarter"), (4, "4️⃣", "Four in a row-ish"), (5, "🖐️", "High five"),
        (6, "🌓", "Half-year badge"), (7, "🎲", "Lucky seven"), (8, "🐙", "Octopus"), (9, "🐈", "Nine lives"),
        (10, "🔝", "Top ten"), (11, "🎯", "So close"), (12, "🏆", "The full calendar"),
    ]),
    family("streak", "Weekday streaks", Streak, "Run a macro {} weekdays in a row.", &[
        (3, "🔗", "Three-link chain"), (5, "🖇️", "Full week"), (10, "⛓️", "Fortnight"), (15, "🧵", "No loose threads"),
        (20, "🔥", "Habit formed"), (30, "🌋", "On fire"), (40, "🐉", "Dragon breath"), (60, "💎", "Unbreakable"),
        (90, "🛡️", "Iron quarter"), (120, "⚔️", "Relentless"), (180, "🦾", "Cyborg"), (250, "♾️", "Perpetual motion"),
    ]),
    family("variety", "Different macros", Variety, "Use {} different macros.", &[
        (2, "🧦", "A matching pair"), (3, "🎪", "Three-ring circus"), (5, "🖍️", "Crayon box"), (10, "🧰", "Toolbox"),
        (15, "🎨", "Full palette"), (20, "🍱", "Bento box"), (25, "🔪", "Swiss Army Knife"), (30, "🍭", "Sweet shop"),
        (40, "🎹", "Forty keys"), (50, "🧙", "Spellbook"),
    ]),
    family("built", "Macros built", Built, "Keep {} macros in your libraries.", &[
        (1, "🧩", "First piece"), (3, "🪛", "Tinkerer"), (5, "🔧", "Mechanic"), (10, "🛠️", "Workshop"),
        (15, "🏭", "Small factory"), (20, "🤖", "Robot army"), (30, "🧪", "Mad scientist"), (50, "🏗️", "Architect"),
        (75, "🗄️", "Archivist"), (100, "📦", "Hoarder, respectfully"),
    ]),
    family("shortcuts", "Shortcuts set", Shortcuts, "Give {} macros a shortcut.", &[
        (1, "⌨️", "Bound"), (3, "🎮", "Combo starter"), (5, "🕹️", "Player one"), (10, "🥋", "Black belt"),
        (15, "🧠", "Muscle memory"), (20, "🐙", "Eight arms needed"), (30, "🎼", "Keyboard composer"),
    ]),
    family("burst", "Best hour", BestHour, "{} runs within one clock hour.", &[
        (5, "✨", "Spark"), (10, "💨", "Quick burst"), (20, "⚡", "Zap"), (30, "🌪️", "Whirlwind"),
        (50, "🔥", "Fingers on Fire"), (75, "💥", "Kaboom"), (100, "☢️", "Meltdown"), (150, "🫨", "Keyboard earthquake"),
    ]),
    family("marathon", "Best day", BestDay, "{} runs in one day.", &[
        (5, "🚶", "Light stroll"), (10, "🐕", "Walked the dog"), (20, "🏃", "Jog"), (30, "🚲", "Commute"),
        (50, "🏊", "Lengths"), (75, "🚣", "Rowing hard"), (100, "🥉", "Century day"), (150, "🥈", "Beast mode"),
        (200, "🥇", "Marathon Day"), (300, "🦸", "Superhuman"), (500, "🛸", "Not of this Earth"),
    ]),
    family("bestweek", "Best week", BestWeek, "{} runs in one week.", &[
        (25, "🍪", "Snack week"), (50, "🥪", "Packed lunch"), (100, "🍕", "Pizza week"), (200, "🍔", "Double stack"),
        (300, "🌮", "Taco everyday"), (500, "🍣", "Chef's selection"), (750, "🍰", "Layer cake"), (1_000, "🦃", "The feast"),
    ]),
    family("bestmonth", "Best month", BestMonth, "{} runs in one month.", &[
        (100, "🌧️", "Drizzle"), (250, "🌦️", "Showers"), (500, "⛈️", "Storm"), (1_000, "🌊", "Wave"),
        (1_500, "🏄", "Surfing it"), (2_000, "🌀", "Hurricane"), (3_000, "🐋", "Whale of a month"), (5_000, "🦖", "Monster month"),
    ]),
    family("onehit", "Favourite macro", OneMacro, "Run the same macro {} times.", &[
        (10, "💘", "Crush"), (25, "💐", "Courting"), (50, "💞", "Going steady"), (100, "💍", "Engaged"),
        (250, "💒", "Married"), (500, "🎵", "One-Hit Wonder"), (1_000, "🥂", "Anniversary"), (2_500, "👵", "Golden years"),
        (5_000, "🗿", "Carved in stone"), (10_000, "🛐", "Devotion"),
    ]),
    family("spotless", "Spotless days", SpotlessDays, "{} days of 10 or more runs without a failure.", &[
        (1, "🧼", "Squeaky clean"), (5, "🧽", "Scrubbed"), (10, "🫧", "Sparkling"), (20, "😇", "Angelic"),
        (50, "🦢", "Swan-like"), (100, "💠", "Flawless"), (200, "🏵️", "Perfectionist"),
    ]),
    family("early", "Early mornings", EarlyDays, "Run between 5:00 and 8:00 on {} days.", &[
        (1, "🌅", "Up before the alarm"), (5, "🐓", "Rooster"), (20, "🐦", "Early Bird"), (50, "☀️", "Sunrise regular"),
        (100, "🌄", "Dawn patrol"),
    ]),
    family("office", "Office hours", OfficeDays, "Run only between 9:00 and 17:00 on {} days.", &[
        (1, "👔", "Suited up"), (5, "📎", "Paperclip pusher"), (20, "💼", "Nine to Fiver"), (50, "🪑", "Ergonomic"),
        (100, "🏢", "Employee of the month"), (200, "⌚", "Gold watch"),
    ]),
    family("lunch", "Lunch hours", LunchDays, "Run between 12:00 and 13:00 on {} days.", &[
        (1, "🥨", "Desk snack"), (5, "🥗", "Sad desk salad"), (20, "🥪", "Lunch? What Lunch?"), (50, "🍜", "Noodle at the keys"),
        (100, "🍽️", "Never ate out"),
    ]),
    family("owl", "Late nights", LateDays, "Run after 22:00 on {} days.", &[
        (1, "🌃", "One more thing"), (5, "🕯️", "Burning the candle"), (10, "🦉", "Night Owl"), (25, "🦇", "Creature of the night"),
        (50, "🌚", "The moon knows you"),
    ]),
    family("monday", "Mondays", Mondays, "Run before 10:00 on {} Mondays.", &[
        (1, "😵", "It's Monday"), (5, "☕", "Second coffee"), (10, "🫖", "Monday Survivor"), (25, "🥱", "Unfazed"),
        (40, "🦁", "Monday tamer"),
    ]),
    family("friday", "Friday evenings", FridayEvenings, "Run after 17:00 on {} Fridays.", &[
        (1, "🎉", "Friday, Almost Free"), (5, "🍻", "After hours"), (10, "🪩", "Still here on Friday"), (25, "🫠", "Who needs weekends"),
    ]),
    family("weekend", "Weekends", WeekendDays, "Run on {} weekend days.", &[
        (1, "🛋️", "Just checking"), (5, "⛺", "Weekend Warrior"), (15, "🎣", "Gone working"), (30, "🏋️", "No days off"),
        (50, "🧟", "What is a Saturday?"), (100, "🗿", "Weekends are a myth"),
    ]),
    family("comeback", "Comebacks", Comebacks, "Return after 14 quiet days, {} times.", &[
        (1, "🧟", "Back From the Dead"), (3, "🪃", "Boomerang"), (5, "🐦‍🔥", "Phoenix"),
    ]),
    family("twotimer", "Two computers", TwoComputerDays, "Run on two computers on {} days.", &[
        (1, "💻", "Two-Timer"), (5, "🖥️", "Double life"), (20, "🤹", "Juggler"), (50, "👯", "Twinned"), (100, "🕸️", "Networked"),
    ]),
    family("shift", "Long shifts", LongestShift, "{} hours from the first run of a day to the last.", &[
        (8, "🕗", "A proper shift"), (10, "🕙", "Overtime"), (12, "🕛", "Double shift"), (16, "🥵", "Please go home"),
    ]),
    family("clock", "Around the clock", HoursSeen, "Run at {} different hours of the day.", &[
        (6, "🕕", "Quarter dial"), (12, "🕧", "Half dial"), (18, "⏰", "Most of the day"), (24, "🌍", "Around the Clock"),
    ]),
    family("fullweek", "Seven-day weeks", FullWeeks, "Run on all seven days of {} weeks.", &[
        (1, "🌈", "Full house"), (4, "🎰", "Jackpot month"), (12, "🛎️", "Always open"),
    ]),
    family("mon", "Monday regular", Weekday(1), "Run on {} Mondays.", &[(3, "🥐", "Monday pastry"), (10, "🐌", "Slow start, strong finish"), (25, "💪", "Monday muscle"), (50, "🌞", "Loves Mondays, apparently")]),
    family("tue", "Tuesday regular", Weekday(2), "Run on {} Tuesdays.", &[(3, "🥒", "Cool Tuesday"), (10, "🌮", "Taco Tuesday"), (25, "🐝", "Busy bee"), (50, "🎺", "Tuesday fanfare")]),
    family("wed", "Wednesday regular", Weekday(3), "Run on {} Wednesdays.", &[(3, "🐪", "Hump day"), (10, "⛰️", "Over the hill"), (25, "⚖️", "Perfectly balanced"), (50, "🐫", "Camel caravan")]),
    family("thu", "Thursday regular", Weekday(4), "Run on {} Thursdays.", &[(3, "🔨", "Thor's day"), (10, "🌩️", "Thunderous"), (25, "🪓", "Little Friday"), (50, "🛡️", "Valhalla")]),
    family("fri", "Friday regular", Weekday(5), "Run on {} Fridays.", &[(3, "🩳", "Casual Friday"), (10, "🍩", "Donut day"), (25, "🕺", "Friday feeling"), (50, "🎸", "Rock star Friday")]),
    family("sat", "Saturday regular", Weekday(6), "Run on {} Saturdays.", &[(3, "🧺", "Laundry can wait"), (10, "🚜", "Saturday shift"), (25, "🏚️", "Lawn unmowed")]),
    family("sun", "Sunday regular", Weekday(0), "Run on {} Sundays.", &[(3, "🥞", "Pancakes and macros"), (10, "📺", "Sunday scaries"), (25, "⛪", "Sunday devotion")]),
    hidden(family("vampire", "Small hours", SmallHourDays, "Run between 2:00 and 5:00 on {} days.", &[
        (1, "🧛", "Vampire"), (5, "👻", "Ghost shift"), (20, "💀", "Sleep is a rumour"),
    ])),
    hidden(family("oops", "Mishaps", Failures, "{} failed runs.", &[
        (1, "🐛", "Oops"), (10, "🙈", "Look away"), (50, "🧯", "Firefighter"), (100, "🤡", "Persistent optimist"),
    ])),
];

const fn single(
    id: &'static str,
    art: &'static str,
    title: &'static str,
    detail: &'static str,
    metric: Metric,
) -> Single {
    Single {
        id,
        art,
        title,
        detail,
        metric,
        target: 1,
        secret: false,
    }
}

/// A one-off that is a round, or famous, number of runs.
const fn number(id: &'static str, art: &'static str, title: &'static str, target: u64) -> Single {
    Single {
        id,
        art,
        title,
        detail: "A famous number of runs.",
        metric: Runs,
        target,
        secret: true,
    }
}

const fn secretly(single: Single) -> Single {
    Single {
        secret: true,
        ..single
    }
}

pub const CLOCK: &str = "Hours of the day";
pub const CALENDAR: &str = "Month by month";
pub const DATES: &str = "Special dates";
pub const NUMBERS: &str = "Famous numbers";

/// Listed under their group's title.
#[rustfmt::skip]
pub const SINGLES: &[(&str, &[Single])] = &[
    (CLOCK, &[
        single("hour-0", "🎃", "Midnight snack", "A run at midnight.", Hour(0)),
        single("hour-1", "🌜", "One more, then bed", "A run between 1:00 and 2:00.", Hour(1)),
        single("hour-2", "🦇", "Two a.m. thoughts", "A run between 2:00 and 3:00.", Hour(2)),
        single("hour-3", "🔮", "The 3 a.m. oracle", "A run between 3:00 and 4:00.", Hour(3)),
        single("hour-4", "🥛", "Before the milkman", "A run between 4:00 and 5:00.", Hour(4)),
        single("hour-5", "🐓", "Cock-a-doodle", "A run between 5:00 and 6:00.", Hour(5)),
        single("hour-6", "🧘", "Sunrise yoga", "A run between 6:00 and 7:00.", Hour(6)),
        single("hour-7", "🚿", "Still in a towel", "A run between 7:00 and 8:00.", Hour(7)),
        single("hour-8", "🚌", "School run", "A run between 8:00 and 9:00.", Hour(8)),
        single("hour-9", "📈", "Opening bell", "A run between 9:00 and 10:00.", Hour(9)),
        single("hour-10", "🍪", "Elevenses, early", "A run between 10:00 and 11:00.", Hour(10)),
        single("hour-11", "🤔", "Is it lunch yet?", "A run between 11:00 and 12:00.", Hour(11)),
        single("hour-12", "🔔", "High noon", "A run between 12:00 and 13:00.", Hour(12)),
        single("hour-13", "🥱", "Food coma", "A run between 13:00 and 14:00.", Hour(13)),
        single("hour-14", "📞", "Should've been an email", "A run between 14:00 and 15:00.", Hour(14)),
        single("hour-15", "🍫", "Sugar run", "A run between 15:00 and 16:00.", Hour(15)),
        single("hour-16", "🫖", "Tea time", "A run between 16:00 and 17:00.", Hour(16)),
        single("hour-17", "🚪", "Heading out", "A run between 17:00 and 18:00.", Hour(17)),
        single("hour-18", "🚦", "Rush hour", "A run between 18:00 and 19:00.", Hour(18)),
        single("hour-19", "🍲", "Dinner can wait", "A run between 19:00 and 20:00.", Hour(19)),
        single("hour-20", "📺", "Prime time", "A run between 20:00 and 21:00.", Hour(20)),
        single("hour-21", "🛁", "Bath-time admin", "A run between 21:00 and 22:00.", Hour(21)),
        single("hour-22", "🧸", "Past bedtime", "A run between 22:00 and 23:00.", Hour(22)),
        single("hour-23", "🌠", "The eleventh hour", "A run between 23:00 and midnight.", Hour(23)),
    ]),
    (CALENDAR, &[
        single("month-1", "⛄", "Fresh start", "A run in January.", Month(1)),
        single("month-2", "🧣", "Short and sweet", "A run in February.", Month(2)),
        single("month-3", "🌬️", "March on", "A run in March.", Month(3)),
        single("month-4", "☔", "April showers", "A run in April.", Month(4)),
        single("month-5", "🌸", "May blossom", "A run in May.", Month(5)),
        single("month-6", "🍓", "Strawberry season", "A run in June.", Month(6)),
        single("month-7", "🍦", "Melting keys", "A run in July.", Month(7)),
        single("month-8", "🏖️", "Out of office? No.", "A run in August.", Month(8)),
        single("month-9", "🎒", "Back to school", "A run in September.", Month(9)),
        single("month-10", "🍁", "Leaf peeper", "A run in October.", Month(10)),
        single("month-11", "🧦", "Wool socks", "A run in November.", Month(11)),
        single("month-12", "🎄", "Wrapping up", "A run in December.", Month(12)),
    ]),
    (DATES, &[
        secretly(single("fun-newyear", "🎆", "New Year, Same Macros", "A run on 1 January.", Date(1, 1))),
        single("date-groundhog", "🦫", "Didn't we do this yesterday?", "A run on 2 February.", Date(2, 2)),
        single("date-valentine", "💌", "Married to the job", "A run on 14 February.", Date(2, 14)),
        secretly(single("date-leap", "🐸", "Leap of faith", "A run on 29 February.", Date(2, 29))),
        single("date-pi", "🥧", "Easy as pi", "A run on 14 March.", Date(3, 14)),
        single("date-fools", "🃏", "No joke", "A run on 1 April.", Date(4, 1)),
        single("date-earth", "🌎", "Paperless", "A run on 22 April.", Date(4, 22)),
        single("date-mayday", "🌼", "Labour of love", "A run on 1 May.", Date(5, 1)),
        single("date-fourth", "🌌", "May the macros be with you", "A run on 4 May.", Date(5, 4)),
        single("date-midsummer", "🌞", "Longest day", "A run on 21 June.", Date(6, 21)),
        single("date-sevens", "🎰", "Triple seven", "A run on 7 July.", Date(7, 7)),
        secretly(single("date-cat", "🐱", "A cat walked on it", "A run on 8 August.", Date(8, 8))),
        single("date-programmer", "👾", "Programmer's Day", "A run on 13 September.", Date(9, 13)),
        single("date-pirate", "🏴‍☠️", "Arr, shortcuts", "A run on 19 September.", Date(9, 19)),
        single("date-binary", "🔟", "Binary day", "A run on 10 October.", Date(10, 10)),
        single("date-halloween", "🎃", "Trick or type", "A run on 31 October.", Date(10, 31)),
        single("date-elevens", "🥢", "Four ones", "A run on 11 November.", Date(11, 11)),
        single("date-solstice", "🕯️", "Longest night", "A run on 21 December.", Date(12, 21)),
        secretly(single("date-eve", "🦌", "Not even a mouse", "A run on 24 December.", Date(12, 24))),
        secretly(single("date-christmas", "🎅", "Santa's little helper", "A run on 25 December.", Date(12, 25))),
        single("date-newyeareve", "🥳", "Last one of the year", "A run on 31 December.", Date(12, 31)),
        secretly(single("fun-friday13", "🐈‍⬛", "Feeling Lucky", "A run on Friday the 13th.", Friday13)),
    ]),
    (NUMBERS, &[
        number("number-42", "🌌", "The answer", 42),
        number("number-64", "♟️", "Every square", 64),
        number("number-101", "🐶", "Spots everywhere", 101),
        number("number-128", "💾", "Floppy era", 128),
        number("number-256", "🧮", "One full byte", 256),
        number("number-314", "🥧", "Slice of pi", 314),
        number("number-404", "🔍", "Macro not found", 404),
        number("number-418", "🫖", "I'm a teapot", 418),
        number("number-666", "😈", "Devilishly quick", 666),
        number("number-777", "🍀", "Lucky sevens", 777),
        number("number-1024", "🧊", "A round kilo", 1_024),
        number("number-1234", "🔢", "Easy combination", 1_234),
        number("number-1337", "😎", "Elite", 1_337),
        number("number-2048", "🟨", "Tiles merged", 2_048),
        number("number-4096", "🗃️", "Page filled", 4_096),
        number("number-8192", "🎚️", "Maxed buffers", 8_192),
        number("number-9001", "📈", "Over nine thousand", 9_001),
        number("number-12345", "🧳", "Luggage code", 12_345),
        number("number-31415", "🍰", "More pi", 31_415),
        number("number-44444", "🦆", "Ducks in a row", 44_444),
    ]),
];

#[rustfmt::skip]
pub const TEAM: &[Family] = &[
    family("team-runs", "Runs together", Runs, "{} runs together.", &[
        (100, "🤝", "Handshake"), (250, "👥", "Gathering"), (500, "🪢", "Tied together"), (1_000, "🚀", "Off the mark"),
        (2_500, "🚣", "Rowing in time"), (5_000, "🚂", "Picking up speed"), (7_500, "🚢", "Full steam"),
        (10_000, "🎻", "In full swing"), (15_000, "🐜", "Ant colony"), (20_000, "🐝", "Hive mind"), (25_000, "💪", "A force"),
        (35_000, "🌊", "Tidal"), (50_000, "⚙️", "Well-oiled machine"), (75_000, "🏰", "Stronghold"),
        (100_000, "👑", "Unstoppable"), (150_000, "🌋", "Eruption"), (200_000, "🪐", "Own gravity"),
        (300_000, "🌠", "Legend of the office"), (500_000, "🌌", "Universal"),
    ]),
    family("team-saved", "Time saved together", Saved, "{} hours of typing saved together.", &[
        (1, "⏱️", "First hour"), (5, "🎬", "Film club"), (10, "🏖️", "A day saved"), (25, "🏕️", "Team retreat"),
        (50, "🌴", "Week off, theoretically"), (100, "🗓️", "Weeks saved"), (200, "🛳️", "Cruise"), (300, "🎓", "A course completed"),
        (500, "🏝️", "Months saved"), (750, "🧭", "Expedition"), (1_000, "⌛", "A thousand hours"),
        (2_000, "🏛️", "A working year"),
    ]),
    family("team-typed", "Typed together", Typed, "{} characters typed together.", &[
        (10_000, "🗞️", "Newsletter"), (50_000, "📓", "Minutes of everything"), (100_000, "📘", "Handbook"),
        (500_000, "📚", "Trilogy"), (1_000_000, "🏛️", "Library wing"), (2_500_000, "📜", "Encyclopaedia"),
        (5_000_000, "🗿", "For the ages"), (10_000_000, "🌍", "All the words"),
    ]),
    family("team-days", "Days at work", ActiveDays, "Someone ran a macro on {} different days.", &[
        (1, "🌱", "Day one"), (5, "🌿", "First week"), (10, "🌻", "Settling in"), (20, "🪴", "Office plant survived"),
        (30, "🌳", "Month one"), (50, "🏡", "Home base"), (75, "🧱", "Foundations"), (100, "💯", "Team century"),
        (150, "🏢", "Headquarters"), (200, "🗼", "Landmark"), (260, "🧗", "Working year"), (365, "🎂", "Birthday"),
    ]),
    family("team-weeks", "Weeks together", ActiveWeeks, "Active in {} different weeks.", &[
        (4, "📅", "Four weeks"), (8, "🔁", "Rhythm"), (13, "🍂", "A quarter"), (26, "🌗", "Half year"),
        (39, "🦉", "Veterans"), (52, "🎉", "One year together"),
    ]),
    family("team-months", "Months together", ActiveMonths, "Active in {} different months.", &[
        (2, "2️⃣", "Back again"), (3, "3️⃣", "Quarterly report"), (6, "🌓", "Halfway round"), (9, "🐈", "Nine lives"),
        (12, "🏆", "Full circle"),
    ]),
    family("team-bestday", "Team's best day", BestDay, "{} runs together in one day.", &[
        (10, "☕", "Morning huddle"), (25, "🥯", "Stand-up"), (50, "🏃", "Sprint"), (100, "🔥", "Crunch"),
        (200, "⚡", "Power surge"), (350, "🌪️", "All hands"), (500, "🚨", "Deadline day"), (1_000, "🛸", "Unexplained"),
    ]),
    family("team-bestweek", "Team's best week", BestWeek, "{} runs together in one week.", &[
        (50, "🍪", "Biscuit tin"), (100, "🍕", "Pizza Friday"), (250, "🌮", "Taco fund"), (500, "🍣", "Team dinner"),
        (1_000, "🎂", "Cake for all"), (2_000, "🍾", "Champagne"),
    ]),
    family("team-bestmonth", "Team's best month", BestMonth, "{} runs together in one month.", &[
        (250, "🌦️", "Warm-up month"), (500, "⛈️", "Brainstorm"), (1_000, "🌊", "Big wave"), (2_500, "🌀", "Hurricane season"),
        (5_000, "🐋", "Whale"), (10_000, "🦖", "Godzilla month"),
    ]),
    family("team-streak", "Team streaks", Streak, "Someone ran a macro {} weekdays in a row.", &[
        (5, "🔗", "Linked week"), (10, "⛓️", "Chain gang"), (20, "🔥", "Torch passed"), (40, "🏃", "Relay"),
        (60, "💎", "Unbroken"), (120, "🛡️", "Shield wall"), (250, "♾️", "Never closed"),
    ]),
    family("team-size", "Team size", Members, "{} people in the team.", &[
        (2, "👯", "Dynamic duo"), (3, "🎸", "Power trio"), (5, "🖐️", "Five-a-side"), (8, "🚣", "Full boat"),
        (10, "⚽", "Nearly eleven"), (15, "🏉", "Squad"), (20, "🚌", "Bus trip"),
    ]),
    family("team-weekend", "Weekend crew", WeekendDays, "Someone ran a macro on {} weekend days.", &[
        (1, "🛎️", "Who's on call?"), (5, "⛺", "Weekend shift"), (20, "🧟", "Nobody rests"), (50, "🗿", "Seven-day operation"),
    ]),
];
