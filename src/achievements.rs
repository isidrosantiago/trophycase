//! What is known about each achievement.
//!
//! The game reports numbers only. Their names were matched with the game's own
//! data and public guides.

/// How many there are. Their IDs are 1 to 54.
pub const TOTAL: usize = 54;

struct Achievement {
    name: &'static str,
    gamerscore: u32,
    /// What to do for it.
    goal: &'static str,
    /// Xbox keeps it hidden until it is unlocked.
    secret: bool,
}

const fn open(name: &'static str, gamerscore: u32, goal: &'static str) -> Achievement {
    Achievement { name, gamerscore, goal, secret: false }
}

const fn secret(name: &'static str, gamerscore: u32, goal: &'static str) -> Achievement {
    Achievement { name, gamerscore, goal, secret: true }
}

/// In the order of their IDs, from 1.
const KNOWN: [Achievement; TOTAL] = [
    // 1
    secret("Just Like Paradise", 5, "Complete Gone Fishing"),
    secret("Paradise Lost", 20, "Complete Chapter 1"),
    secret("T**s Ass Drug Money", 20, "Complete Chapter 2"),
    secret("Vice City, Baby!", 20, "Complete Chapter 3"),
    secret("Top Of The World, Ma", 20, "Complete Chapter 4"),
    secret("You Gotta Know When to Get Off", 50, "Complete the final mission"),
    secret("Trust", 10, "Complete Breakfast Run"),
    secret("Break the Bank", 25, "Complete The Cartel Heist"),
    secret("Family Matters", 15, "Complete Child's Play"),
    secret("DWNFALL", 15, "Complete Headliners"),
    // 11
    secret("Hi-Jacked", 25, "Complete VCIA Takedown"),
    secret("Snow Storm", 25, "Complete Operation Savage Glory"),
    open("A Long Road", 100, "Attain 100% completion"),
    open("Cunning Stunts", 40, "Complete 250 stunts"),
    open("Master of None", 20, "Try each type of activity once"),
    open("The Shootist", 40, "Earn a gold medal in all Shooting Range challenges"),
    open("Top Fun", 15, "Win a Top Fun drone race at every location"),
    open("Earn Cash, Not Kudos", 20, "Win 20 different races"),
    open("Baited My Tackle", 10, "Beat Cal in a fishing challenge"),
    open("Stick Fiddler", 10, "Complete an arcade game"),
    // 21
    secret("Road to Rehabilitation", 15, "Complete the final mission for Andy"),
    secret("This Was No Boat Accident", 15, "Complete the final mission for Kenton"),
    secret("The Lone Rider", 15, "Complete the final mission for Billy"),
    open("Strangers & Freaks", 30, "Complete 8 mission strands for strangers"),
    secret("Supply & Demand", 20, "Complete the final mission for Randy"),
    secret("Spin On This!", 15, "Complete the final mission for Tyrone"),
    open("Positive Mental Attitude", 10, "Meditate at every spot across Leonida"),
    secret("Fair Game", 15, "Hunt a unique animal for Bret"),
    open("Don't Touch My Deck", 30, "Complete 3 collectible card sets"),
    open("You WAiNKer!", 30, "WAiNK it at 100 locations"),
    // 31
    open("One Last Thing", 5, "Complete 50 challenges"),
    open("Hot Together", 20, "Lose a 4 star wanted level with your partner"),
    open("Retail Therapy", 20, "Rob 3 shops back-to-back with your partner while wanted"),
    open("Whip It Good", 20, "Discover 100 vehicles"),
    open("Gunslinger", 10, "Take down 5 enemies in one use of Combat Focus"),
    secret("Catch Me If You Can", 10, "Steal a passenger jet at VCIA and fly away"),
    secret("Challenging Tank", 10, "Fight in a stolen Rhino tank"),
    open("Sneakthief", 10, "Rob a jewelry store without being detected"),
    open("Maximum Withdrawal", 40, "Rob 5 bank vaults and escape"),
    open("A Classic Blitz Play", 10, "Rob an armored truck and escape"),
    // 41
    open("The Goodtime State", 20, "Explore all of Leonida"),
    open("Pest Control", 20, "Rob an illegal operation of each gang"),
    secret("In The Beginning...", 5, "Drink an Apple Martini at the Ocean View rooftop bar"),
    secret("Capital Offense", 5, "Drive the Banshee out through the showroom window"),
    secret("Let's Go Bowling", 5, "Take the 3 valuables from Kingpin Bowling"),
    secret("Personal Best", 5, "Max out Strength for both Jason and Lucia"),
    secret("Actions Speak Louder", 5, "Make 500 Criminal Profile choices"),
    secret("Bad Luck, I Guess", 5, "Rob the Little Cuba Payday Loans again as Lucia"),
    secret("The Truth Is Out There", 5, "See the UFO near the Starlet Motel"),
    secret("Ten Pin", 5, "Kick 10 people from a bike within 60 seconds"),
    // 51
    open("Dime on the Dollar", 20, "Earn $250,000 laundering marked bills"),
    open("Treat Yo Self", 15, "Spend $100,000 across all shops"),
    open("Little Boxes", 15, "Buy all garage properties"),
    open("On the Spot", 15, "Register 10 vehicles to the Scooter Bros app"),
];

/// IDs whose names are only a good guess; the notice in the README lists them.
/// Take one out when it was seen unlocking for what its goal says.
const UNPROVEN: [u32; 4] = [32, 38, 40, 48];

pub fn is_proven(id: u32) -> bool {
    known(id).is_some() && !UNPROVEN.contains(&id)
}

fn known(id: u32) -> Option<&'static Achievement> {
    KNOWN.get((id as usize).checked_sub(1)?)
}

/// Its name, or its number if the game has more than expected.
pub fn name(id: u32) -> String {
    known(id).map_or_else(|| format!("Achievement #{id}"), |a| a.name.to_owned())
}

/// Its name and goal for someone who may not have unlocked it: secrets stay secret.
pub fn shown(id: u32, unlocked: bool) -> (String, &'static str) {
    match known(id) {
        Some(a) if a.secret && !unlocked => ("Secret achievement".to_owned(), "Keep playing to find out"),
        a => (name(id), a.map_or("", |a| a.goal)),
    }
}

pub fn is_secret(id: u32) -> bool {
    known(id).is_some_and(|a| a.secret)
}

pub fn gamerscore(id: u32) -> Option<u32> {
    known(id).map(|a| a.gamerscore)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_adds_up() {
        assert_eq!(KNOWN.iter().map(|a| a.gamerscore).sum::<u32>(), 1000);
        assert_eq!(KNOWN.iter().filter(|a| a.secret).count(), 28);
        let mut names: Vec<_> = KNOWN.iter().map(|a| a.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), TOTAL);
    }

    /// The two seen unlocking or moving in the running game, and the ends.
    #[test]
    fn ids_find_their_names() {
        for (id, expected) in [(1, "Just Like Paradise"), (18, "Earn Cash, Not Kudos"), (50, "Ten Pin"), (54, "On the Spot")] {
            assert_eq!(name(id), expected);
        }
        assert_eq!((name(0), name(55)), ("Achievement #0".into(), "Achievement #55".into()));
        assert_eq!(gamerscore(55), None);
    }

    #[test]
    fn guesses_are_marked() {
        assert_eq!((1..=TOTAL as u32).filter(|&id| !is_proven(id)).collect::<Vec<_>>(), UNPROVEN);
        assert!(!is_proven(55), "a number the mod does not know");
    }

    #[test]
    fn secrets_show_once_unlocked() {
        assert_eq!(shown(50, false).0, "Secret achievement");
        assert!(!shown(50, false).1.contains("bike"));
        assert_eq!(shown(50, true), ("Ten Pin".into(), "Kick 10 people from a bike within 60 seconds"));
        assert_eq!(shown(14, false), ("Cunning Stunts".into(), "Complete 250 stunts"));
        assert_eq!(shown(55, false), ("Achievement #55".into(), ""));
    }
}
