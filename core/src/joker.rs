use crate::card::{Card, Edition, Enhancement, Suit, Value};
use crate::effect::{Effects, RuleFlag};
use crate::game::Game;
use crate::hand::{MadeHand, SelectHand};
use crate::rank::HandRank;
use rand::Rng;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use strum::IntoEnumIterator;

pub use balatro_types::joker::*;

static JOKER_ID_COUNTER: AtomicUsize = AtomicUsize::new(1);

pub(crate) fn mint_joker_id() -> usize {
    JOKER_ID_COUNTER.fetch_add(1, Ordering::SeqCst)
}

pub(crate) fn ensure_joker_id_counter_past(max_seen: usize) {
    JOKER_ID_COUNTER.fetch_max(max_seen + 1, Ordering::SeqCst);
}

/// Assigns a fresh rotating selector to joker if it's a selector-type joker.
pub(crate) fn roll_discard_selector<R: Rng + ?Sized>(rng: &mut R, j: &mut Jokers) {
    const SUITS: [Suit; 4] = [Suit::Spade, Suit::Club, Suit::Heart, Suit::Diamond];
    const VALUES: [Value; 13] = [
        Value::Two,
        Value::Three,
        Value::Four,
        Value::Five,
        Value::Six,
        Value::Seven,
        Value::Eight,
        Value::Nine,
        Value::Ten,
        Value::Jack,
        Value::Queen,
        Value::King,
        Value::Ace,
    ];
    match j {
        Jokers::Castle(_) => {
            let suit = SUITS[rng.gen_range(0..SUITS.len())];
            j.state_mut().selector = Some(SelectorValue::Suit(suit));
        }
        Jokers::MailInRebate(_) => {
            let value = VALUES[rng.gen_range(0..VALUES.len())];
            j.state_mut().selector = Some(SelectorValue::Value(value));
        }
        _ => {}
    }
}

fn on_score(f: impl Fn(&mut Game, MadeHand) + Send + 'static) -> Effects {
    Effects::OnScore(Arc::new(Mutex::new(f)))
}

fn on_discard(f: impl Fn(&mut Game, MadeHand) + Send + 'static) -> Effects {
    Effects::OnDiscard(Arc::new(Mutex::new(f)))
}

fn on_round_end(f: impl Fn(&mut Game) + Send + 'static) -> Effects {
    Effects::OnRoundEnd(Arc::new(Mutex::new(f)))
}

fn xmult(g: &mut Game, x: f64) {
    g.mult = (g.mult as f64 * x) as usize;
}

fn counter(g: &mut Game, id: usize) -> f32 {
    g.joker_state_mut(id).map(|s| s.counter).unwrap_or(0.0)
}

fn add_counter(g: &mut Game, id: usize, delta: f32) -> f32 {
    match g.joker_state_mut(id) {
        Some(s) => {
            s.counter += delta;
            s.counter
        }
        None => 0.0,
    }
}

/// Scoring cards that aren't debuffed.
fn scoring(g: &Game, hand: &MadeHand) -> Vec<Card> {
    g.non_debuffed(hand.hand.cards().iter())
}

/// Suits present among `cards`, Wild cards filling missing suits last (Seeing Double, Flower Pot).
fn suits_present(g: &Game, cards: &[Card]) -> Vec<Suit> {
    let mut found: Vec<Suit> = Vec::new();
    let mut wilds = 0;
    for c in cards {
        if c.enhancement == Some(Enhancement::Wild) {
            wilds += 1;
            continue;
        }
        for suit in [Suit::Club, Suit::Spade, Suit::Heart, Suit::Diamond] {
            if g.suit_is(c, suit) && !found.contains(&suit) {
                found.push(suit);
                break;
            }
        }
    }
    for suit in [Suit::Club, Suit::Spade, Suit::Heart, Suit::Diamond] {
        if wilds > 0 && !found.contains(&suit) {
            found.push(suit);
            wilds -= 1;
        }
    }
    found
}

/// `balatro_types::Jokers` already supplies all static joker data
/// (name/rarity/cost/desc/category/etc.) as inherent methods.
/// The one thing that can't live there is game behavior.
pub trait JokerEffects {
    fn effects(&self, game: &Game) -> Vec<Effects>;

    /// Whether this joker's `effects()` has real logic behind it.
    /// Keeps unimplemented jokers out of shop/pack generation.
    fn is_implemented(&self) -> bool;
}

impl JokerEffects for Jokers {
    fn effects(&self, game: &Game) -> Vec<Effects> {
        let _ = game;
        match self {
            Self::TheJoker(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    g.mult += 4;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::GreedyJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    let diamonds = g
                        .non_debuffed(hand.hand.cards().iter())
                        .iter()
                        .filter(|c| g.suit_is(c, Suit::Diamond))
                        .count();
                    g.mult += diamonds * 3
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::LustyJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    let hearts = g
                        .non_debuffed(hand.hand.cards().iter())
                        .iter()
                        .filter(|c| g.suit_is(c, Suit::Heart))
                        .count();
                    g.mult += hearts * 3
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::WrathfulJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    let spades = g
                        .non_debuffed(hand.hand.cards().iter())
                        .iter()
                        .filter(|c| g.suit_is(c, Suit::Spade))
                        .count();
                    g.mult += spades * 3
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::GluttonousJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    let clubs = g
                        .non_debuffed(hand.hand.cards().iter())
                        .iter()
                        .filter(|c| g.suit_is(c, Suit::Club))
                        .count();
                    g.mult += clubs * 3
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::JollyJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_pair().is_some() {
                        g.mult += 8
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::ZanyJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_three_of_kind().is_some() {
                        g.mult += 12
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::MadJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_two_pair().is_some() {
                        g.mult += 10
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::CrazyJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_straight().is_some() {
                        g.mult += 12
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::DrollJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_flush().is_some() {
                        g.mult += 10
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::SlyJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_pair().is_some() {
                        g.chips += 50
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::WilyJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_three_of_kind().is_some() {
                        g.chips += 100
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::CleverJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_two_pair().is_some() {
                        g.chips += 80
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::DeviousJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_straight().is_some() {
                        g.chips += 100
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::CraftyJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_flush().is_some() {
                        g.chips += 80
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::HalfJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.len() <= 3 {
                        g.mult += 20;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::JokerStencil(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let empty = g.joker_slots().saturating_sub(g.jokers.len());
                    if empty > 0 {
                        g.mult *= empty;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Banner(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    g.chips += 30 * g.discards();
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::MysticSummit(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    if g.discards() == 0 {
                        g.mult += 15;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Supernova(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    g.mult += g.planetarium.level(hand.rank).plays;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::RideTheBus(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    let has_face = g
                        .non_debuffed(hand.hand.cards().iter())
                        .iter()
                        .any(|c| g.is_face_card(c));
                    if has_face {
                        g.consecutive_hands_without_face_card = 0;
                    } else {
                        g.consecutive_hands_without_face_card += 1;
                        g.mult += g.consecutive_hands_without_face_card;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::CardSharp(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if g.hand_ranks_played_this_round.contains(&hand.rank) {
                        g.mult *= 3;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Obelisk(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    // RoyalFlush shares Planetarium storage with
                    // StraightFlush, normalize this
                    let played_rank = if hand.rank == HandRank::RoyalFlush {
                        HandRank::StraightFlush
                    } else {
                        hand.rank
                    };
                    if played_rank == g.most_played_hand_rank() {
                        g.consecutive_hands_not_most_played_type = 0;
                    } else {
                        g.consecutive_hands_not_most_played_type += 1;
                        g.mult +=
                            (g.mult as f64 * 0.2 * g.consecutive_hands_not_most_played_type as f64)
                                as usize;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::WeeJoker(wee) => {
                let id = wee.instance_id;
                let apply = move |g: &mut Game, hand: MadeHand| {
                    let twos = hand
                        .hand
                        .cards()
                        .iter()
                        .filter(|c| c.value == Value::Two)
                        .count();
                    let counter = match g.joker_state_mut(id) {
                        Some(state) => {
                            state.counter += 8.0 * twos as f32;
                            state.counter
                        }
                        None => return,
                    };
                    g.chips += counter as usize;
                };
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::SpareTrousers(st) => {
                let id = st.instance_id;
                let apply = move |g: &mut Game, hand: MadeHand| {
                    let has_two_pair = hand.hand.is_two_pair().is_some();
                    let counter = match g.joker_state_mut(id) {
                        Some(state) => {
                            if has_two_pair {
                                state.counter += 2.0;
                            }
                            state.counter
                        }
                        None => return,
                    };
                    g.mult += counter as usize;
                };
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Fibonacci(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in _hand.hand.cards() {
                        if card.value == Value::Ace
                            || card.value == Value::Two
                            || card.value == Value::Three
                            || card.value == Value::Five
                            || card.value == Value::Eight
                        {
                            g.mult += 8;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::ScaryFace(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in g.non_debuffed(_hand.hand.cards().iter()) {
                        if g.is_face_card(&card) {
                            g.chips += 30;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::AbstractJoker(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    g.mult += g.jokers.len() * 3;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Pareidolia(_) => vec![Effects::RuleFlag(RuleFlag::AllCardsAreFace)],
            Self::EvenSteven(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in _hand.hand.cards() {
                        if g.is_even(&card) {
                            g.mult += 4;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::OddTodd(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in _hand.hand.cards() {
                        if g.is_odd(&card) {
                            g.chips += 31;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Scholar(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in _hand.hand.cards() {
                        if card.value == Value::Ace {
                            g.chips += 20;
                            g.mult += 4;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::BusinessCard(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in g.non_debuffed(_hand.hand.cards().iter()) {
                        if g.is_face_card(&card) && g.prob_roll(1, 2) {
                            g.money += 2;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::FacelessJoker(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    let faces = hand.all.iter().filter(|c| g.is_face_card(c)).count();
                    if faces >= 3 {
                        g.money += 5;
                    }
                }
                vec![Effects::OnDiscard(Arc::new(Mutex::new(apply)))]
            }
            Self::Baron(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let kings = g
                        .non_debuffed(g.available.not_selected().iter())
                        .iter()
                        .filter(|c| c.value == Value::King)
                        .count();
                    for _ in 0..kings {
                        g.mult = (g.mult as f64 * 1.5) as usize;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::MidasMask(_) => {
                fn apply(g: &mut Game, hand: &mut MadeHand) {
                    // only cards that are actually scored (hand.hand), not
                    // unscored kickers (hand.all), become Gold
                    let cards: Vec<Card> = hand
                        .hand
                        .cards()
                        .into_iter()
                        .map(|mut c| {
                            if g.is_face_card(&c) && !g.is_card_debuffed(&c) {
                                c.enhancement = Some(Enhancement::Gold);
                                g.mutate_card(c.id, |c| c.enhancement = Some(Enhancement::Gold));
                            }
                            c
                        })
                        .collect();
                    hand.hand = SelectHand::new(cards);
                }
                vec![Effects::OnModifyHand(Arc::new(Mutex::new(apply)))]
            }
            Self::Photograph(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in g.non_debuffed(_hand.hand.cards().iter()) {
                        if g.is_face_card(&card) {
                            g.mult *= 2;
                            break;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::ReservedParking(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in g.non_debuffed(g.available.not_selected().iter()) {
                        if g.is_face_card(&card) && g.prob_roll(1, 2) {
                            g.money += 1;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::BaseballCard(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let uncommon = g
                        .jokers
                        .iter()
                        .filter(|j| j.rarity() == Rarity::Uncommon)
                        .count();
                    for _ in 0..uncommon {
                        g.mult = (g.mult as f64 * 1.5) as usize;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Bull(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    g.chips += g.money * 2;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::WalkieTalkie(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in _hand.hand.cards() {
                        if card.value == Value::Ten || card.value == Value::Four {
                            g.chips += 10;
                            g.mult += 4;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::SmileyFace(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in g.non_debuffed(_hand.hand.cards().iter()) {
                        if g.is_face_card(&card) {
                            g.mult += 5;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::GoldenTicket(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in _hand.hand.cards() {
                        if card.enhancement == Some(Enhancement::Gold) {
                            g.money += 4;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Acrobat(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    if g.plays == 0 {
                        g.mult *= 3;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::RoughGem(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in g.non_debuffed(_hand.hand.cards().iter()) {
                        if g.suit_is(&card, Suit::Diamond) {
                            g.money += 1;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Bloodstone(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in g.non_debuffed(_hand.hand.cards().iter()) {
                        if g.suit_is(&card, Suit::Heart) && g.prob_roll(1, 2) {
                            g.mult += g.mult / 2;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Arrowhead(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    for card in g.non_debuffed(hand.hand.cards().iter()) {
                        if g.suit_is(&card, Suit::Spade) {
                            g.chips += 50;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::OnyxAgate(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    for card in g.non_debuffed(hand.hand.cards().iter()) {
                        if g.suit_is(&card, Suit::Club) {
                            g.mult += 7;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::ShootTheMoon(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    for card in g.available.not_selected() {
                        if card.value == Value::Queen {
                            g.mult += 13;
                        }
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::RaisedFist(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    // no dedicated numeric "rank" accessor exists; chips() is the
                    // closest analog to the card's face rank
                    // TODO: need to do this with rank ord?
                    let lowest = g.available.not_selected().iter().map(|c| c.chips()).min();
                    if let Some(lowest) = lowest {
                        g.mult += lowest * 2;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::TheDuo(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_pair().is_some() {
                        g.mult *= 2;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::TheTrio(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_three_of_kind().is_some() {
                        g.mult *= 3;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::TheFamily(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_four_of_kind().is_some() {
                        g.mult *= 4;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::TheOrder(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_straight().is_some() {
                        g.mult *= 3;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::TheTribe(_) => {
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.hand.is_flush().is_some() {
                        g.mult *= 2;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::StoneJoker(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let count = g
                        .full_deck()
                        .iter()
                        .filter(|c| c.enhancement == Some(Enhancement::Stone))
                        .count();
                    g.chips += count * 25;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::SteelJoker(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let count = g
                        .full_deck()
                        .iter()
                        .filter(|c| c.enhancement == Some(Enhancement::Steel))
                        .count();
                    g.mult += (g.mult as f64 * 0.2 * count as f64) as usize;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::BlueJoker(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    g.chips += g.deck.len() * 2;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Erosion(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let deficit = 52usize.saturating_sub(g.full_deck().len());
                    g.mult += deficit * 4;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::DriversLicense(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let enhanced = g
                        .full_deck()
                        .iter()
                        .filter(|c| c.enhancement.is_some())
                        .count();
                    if enhanced >= 16 {
                        g.mult *= 3;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Dusk(_) => {
                fn extra(g: &mut Game, _card: Card, _pos: usize) -> usize {
                    if g.plays == 0 {
                        1
                    } else {
                        0
                    }
                }
                vec![Effects::TriggerCountPlayed(Arc::new(Mutex::new(extra)))]
            }
            Self::Hack(_) => {
                fn extra(_g: &mut Game, card: Card, _pos: usize) -> usize {
                    if matches!(
                        card.value,
                        Value::Two | Value::Three | Value::Four | Value::Five
                    ) {
                        1
                    } else {
                        0
                    }
                }
                vec![Effects::TriggerCountPlayed(Arc::new(Mutex::new(extra)))]
            }
            Self::SockAndBuskin(_) => {
                fn extra(g: &mut Game, card: Card, _pos: usize) -> usize {
                    if g.is_face_card(&card) {
                        1
                    } else {
                        0
                    }
                }
                vec![Effects::TriggerCountPlayed(Arc::new(Mutex::new(extra)))]
            }
            Self::HangingChad(_) => {
                // House rule: retrigger the 1st and 2nd scoring cards once each.
                fn extra(_g: &mut Game, _card: Card, pos: usize) -> usize {
                    usize::from(pos < 2)
                }
                vec![Effects::TriggerCountPlayed(Arc::new(Mutex::new(extra)))]
            }
            Self::Mime(_) => {
                fn extra(_g: &mut Game, _card: Card, _pos: usize) -> usize {
                    1
                }
                vec![Effects::TriggerCountHeld(Arc::new(Mutex::new(extra)))]
            }
            Self::TradingCard(_) => {
                // "First discard of round" == self.discards already
                // decremented to config.discards - 1 by the time this fires
                // (discard_selected decrements before invoking OnDiscard).
                fn apply(g: &mut Game, hand: MadeHand) {
                    if hand.all.len() == 1
                        && g.discards_remaining == g.discards_per_round().saturating_sub(1)
                    {
                        g.destroy_card(hand.all[0].id);
                        g.money += 3;
                    }
                }
                vec![Effects::OnDiscard(Arc::new(Mutex::new(apply)))]
            }
            Self::GreenJoker(_) => {
                // config.plays/config.discards - remaining == used this
                // round, both already reset to config values in clear_blind.
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let hands_played = g.plays_per_round().saturating_sub(g.plays);
                    let discards_used = g.discards_per_round().saturating_sub(g.discards_remaining);
                    let delta = hands_played as i64 - discards_used as i64;
                    g.mult = (g.mult as i64 + delta).max(0) as usize;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::HitTheRoad(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let jacks = g
                        .non_debuffed(g.discarded_this_round.iter())
                        .iter()
                        .filter(|c| c.value == Value::Jack)
                        .count();
                    g.mult += (g.mult as f64 * 0.5 * jacks as f64) as usize;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Yorick(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    let levels = g.total_cards_discarded / 23;
                    g.mult += (g.mult as f64 * levels as f64) as usize;
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::Castle(castle) => {
                // Selector is picked in Game::clear_blind (round-scoped, "changes
                // every round"), *after* effects() is typically last rebuilt
                // (buy/sell/pack-add), must be looked up live.
                let id = castle.instance_id;
                let apply = move |g: &mut Game, _hand: MadeHand| {
                    let Some(SelectorValue::Suit(suit)) =
                        g.joker_state_mut(id).and_then(|s| s.selector)
                    else {
                        return;
                    };
                    let count = g
                        .non_debuffed(g.discarded_this_round.iter())
                        .iter()
                        .filter(|c| g.suit_is(c, suit))
                        .count();
                    g.chips += count * 3;
                };
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            Self::MailInRebate(mail) => {
                // Immediate payout on the triggering discard itself, not an
                // accumulated round total - unlike Castle/HitTheRoad, matches
                // real card text ("Earn $5 for each discarded [rank]"). Selector
                // looked up live for the same reason as Castle above.
                let id = mail.instance_id;
                let apply = move |g: &mut Game, hand: MadeHand| {
                    let Some(SelectorValue::Value(value)) =
                        g.joker_state_mut(id).and_then(|s| s.selector)
                    else {
                        return;
                    };
                    let count = hand.all.iter().filter(|c| c.value == value).count();
                    g.money += count * 5;
                };
                vec![Effects::OnDiscard(Arc::new(Mutex::new(apply)))]
            }
            Self::Luchador(_) => {
                fn apply(g: &mut Game) {
                    g.boss_disabled_by_luchador = true;
                }
                vec![Effects::OnSell(Arc::new(Mutex::new(apply)))]
            }
            Self::Matador(_) => {
                fn apply(g: &mut Game, _hand: MadeHand) {
                    if g.boss_triggered_this_hand {
                        g.money += 8;
                    }
                }
                vec![Effects::OnScore(Arc::new(Mutex::new(apply)))]
            }
            // ---- money
            Self::ToDoList(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, hand: MadeHand| {
                    let rank = if hand.rank == HandRank::RoyalFlush {
                        HandRank::StraightFlush
                    } else {
                        hand.rank
                    };
                    let target = g.joker_state_mut(id).and_then(|s| s.selector);
                    if target == Some(SelectorValue::Hand(rank)) {
                        g.money += 4;
                    }
                })]
            }
            Self::DelayedGratification(_) => vec![on_round_end(|g: &mut Game| {
                let full = g.discards_per_round();
                if g.discards_remaining == full {
                    g.pay_at_cashout("DelayedGratification", 2 * full);
                }
            })],
            Self::GoldenJoker(_) => vec![on_round_end(|g: &mut Game| {
                g.pay_at_cashout("GoldenJoker", 4);
            })],
            Self::Cloud9(_) => vec![on_round_end(|g: &mut Game| {
                let nines = g
                    .full_deck()
                    .iter()
                    .filter(|c| c.value == Value::Nine && c.enhancement != Some(Enhancement::Stone))
                    .count();
                g.pay_at_cashout("Cloud9", nines);
            })],
            Self::Rocket(j) => {
                let id = j.instance_id;
                vec![on_round_end(move |g: &mut Game| {
                    // blind is None right after a boss is beaten (the ante has moved on)
                    if g.blind.is_none() {
                        add_counter(g, id, 2.0);
                    }
                    let dollars = 1 + counter(g, id) as usize;
                    g.pay_at_cashout("Rocket", dollars);
                })]
            }
            Self::Satellite(_) => vec![on_round_end(|g: &mut Game| {
                let mut unique = g.tracking.planets_used.clone();
                unique.sort_by_key(|p| *p as usize);
                unique.dedup();
                g.pay_at_cashout("Satellite", unique.len());
            })],
            Self::Egg(j) => {
                let id = j.instance_id;
                vec![on_round_end(move |g: &mut Game| {
                    if let Some(s) = g.joker_state_mut(id) {
                        s.extra_value += 3;
                    }
                })]
            }
            Self::GiftCard(_) => vec![on_round_end(|g: &mut Game| {
                for j in g.jokers.iter_mut() {
                    j.state_mut().extra_value += 1;
                }
            })],

            // ---- conditional scoring
            Self::Blackboard(_) => vec![on_score(|g: &mut Game, _hand: MadeHand| {
                let held = g.available.not_selected();
                if held
                    .iter()
                    .all(|c| g.suit_is(c, Suit::Spade) || g.suit_is(c, Suit::Club))
                {
                    xmult(g, 3.0);
                }
            })],
            Self::Bootstraps(_) => vec![on_score(|g: &mut Game, _hand: MadeHand| {
                g.mult += 2 * (g.money / 5);
            })],
            Self::SeeingDouble(_) => vec![on_score(|g: &mut Game, hand: MadeHand| {
                let cards = scoring(g, &hand);
                let suits = suits_present(g, &cards);
                if suits.contains(&Suit::Club) && suits.iter().any(|s| *s != Suit::Club) {
                    xmult(g, 2.0);
                }
            })],
            Self::FlowerPot(_) => vec![on_score(|g: &mut Game, hand: MadeHand| {
                let cards = scoring(g, &hand);
                if suits_present(g, &cards).len() == 4 {
                    xmult(g, 3.0);
                }
            })],
            Self::Stuntman(_) => vec![on_score(|g: &mut Game, _hand: MadeHand| {
                g.chips += 250;
            })],
            Self::Swashbuckler(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, _hand: MadeHand| {
                    let total: usize = g
                        .jokers
                        .iter()
                        .filter(|j| j.instance_id() != id)
                        .map(|j| g.joker_sell_value(j))
                        .sum();
                    g.mult += total;
                })]
            }
            Self::Misprint(_) => vec![on_score(|g: &mut Game, _hand: MadeHand| {
                g.mult += g.roll_range(0, 23);
            })],
            Self::AncientJoker(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, hand: MadeHand| {
                    let Some(SelectorValue::Suit(suit)) =
                        g.joker_state_mut(id).and_then(|s| s.selector)
                    else {
                        return;
                    };
                    for c in scoring(g, &hand) {
                        if g.suit_is(&c, suit) {
                            xmult(g, 1.5);
                        }
                    }
                })]
            }
            Self::TheIdol(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, hand: MadeHand| {
                    let Some(SelectorValue::Card(value, suit)) =
                        g.joker_state_mut(id).and_then(|s| s.selector)
                    else {
                        return;
                    };
                    for c in scoring(g, &hand) {
                        if c.value == value
                            && c.enhancement != Some(Enhancement::Stone)
                            && g.suit_is(&c, suit)
                        {
                            xmult(g, 2.0);
                        }
                    }
                })]
            }
            Self::Cavendish(j) => {
                let id = j.instance_id;
                vec![
                    on_score(|g: &mut Game, _hand: MadeHand| xmult(g, 3.0)),
                    on_round_end(move |g: &mut Game| {
                        if g.prob_roll(1, 1000) {
                            g.remove_joker(id);
                        }
                    }),
                ]
            }
            Self::GrosMichel(j) => {
                let id = j.instance_id;
                vec![
                    on_score(|g: &mut Game, _hand: MadeHand| g.mult += 15),
                    on_round_end(move |g: &mut Game| {
                        if g.prob_roll(1, 6) {
                            g.remove_joker(id);
                        }
                    }),
                ]
            }
            Self::Triboulet(_) => vec![on_score(|g: &mut Game, hand: MadeHand| {
                for c in scoring(g, &hand) {
                    if matches!(c.value, Value::King | Value::Queen)
                        && c.enhancement != Some(Enhancement::Stone)
                    {
                        xmult(g, 2.0);
                    }
                }
            })],
            Self::Throwback(_) => vec![on_score(|g: &mut Game, _hand: MadeHand| {
                let x = 1.0 + 0.25 * g.tracking.blinds_skipped as f64;
                xmult(g, x);
            })],

            // ---- scaling
            Self::Ramen(j) => {
                let id = j.instance_id;
                vec![
                    on_score(move |g: &mut Game, _hand: MadeHand| {
                        let x = 2.0 - counter(g, id) as f64;
                        xmult(g, x);
                    }),
                    on_discard(move |g: &mut Game, hand: MadeHand| {
                        let lost = add_counter(g, id, 0.01 * hand.all.len() as f32);
                        if 2.0 - lost <= 1.0 + 1e-4 {
                            g.remove_joker(id);
                        }
                    }),
                ]
            }
            Self::IceCream(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, _hand: MadeHand| {
                    let chips = 100usize.saturating_sub(counter(g, id) as usize);
                    g.chips += chips;
                    if chips <= 5 {
                        g.remove_joker(id);
                    } else {
                        add_counter(g, id, 5.0);
                    }
                })]
            }
            Self::Popcorn(j) => {
                let id = j.instance_id;
                vec![
                    on_score(move |g: &mut Game, _hand: MadeHand| {
                        g.mult += 20usize.saturating_sub(counter(g, id) as usize);
                    }),
                    on_round_end(move |g: &mut Game| {
                        if 20.0 - counter(g, id) <= 4.0 {
                            g.remove_joker(id);
                        } else {
                            add_counter(g, id, 4.0);
                        }
                    }),
                ]
            }
            Self::Runner(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, hand: MadeHand| {
                    let has_straight = SelectHand::new(hand.all.clone())
                        .is_straight_with(g.hand_rules())
                        .is_some();
                    let chips = if has_straight {
                        add_counter(g, id, 15.0)
                    } else {
                        counter(g, id)
                    };
                    g.chips += chips as usize;
                })]
            }
            Self::SquareJoker(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, hand: MadeHand| {
                    let chips = if hand.all.len() == 4 {
                        add_counter(g, id, 4.0)
                    } else {
                        counter(g, id)
                    };
                    g.chips += chips as usize;
                })]
            }
            Self::LuckyCat(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, _hand: MadeHand| {
                    let hits = g.tracking.lucky_triggers_this_hand as f32;
                    let x = 1.0 + add_counter(g, id, 0.25 * hits) as f64;
                    xmult(g, x);
                })]
            }
            Self::Constellation(_)
            | Self::Hologram(_)
            | Self::Madness(_)
            | Self::Vampire(_)
            | Self::GlassJoker(_)
            | Self::Canio(_) => {
                // counter grows elsewhere in Game (planets, cards added, blind select, before scoring,
                // glass / face cards destroyed)
                let id = self.instance_id();
                vec![on_score(move |g: &mut Game, _hand: MadeHand| {
                    let x = 1.0 + counter(g, id) as f64;
                    xmult(g, x);
                })]
            }
            Self::CeremonialDagger(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, _hand: MadeHand| {
                    g.mult += counter(g, id) as usize;
                })]
            }

            // ---- rules
            Self::FourFingers(_) => vec![Effects::RuleFlag(RuleFlag::FourFingers)],
            Self::Shortcut(_) => vec![Effects::RuleFlag(RuleFlag::Shortcut)],
            Self::SmearedJoker(_) => vec![Effects::RuleFlag(RuleFlag::Smeared)],
            Self::Splash(_) => vec![Effects::RuleFlag(RuleFlag::Splash)],
            Self::Showman(_) => vec![Effects::RuleFlag(RuleFlag::Showman)],
            Self::OopsAllSixes(_) => vec![Effects::RuleFlag(RuleFlag::DoubleProbabilities)],
            Self::FortuneTeller(_) => vec![on_score(|g: &mut Game, _hand: MadeHand| {
                g.mult += g.tracking.tarots_used;
            })],
            Self::RedCard(_) | Self::FlashCard(_) => {
                let id = self.instance_id();
                vec![on_score(move |g: &mut Game, _hand: MadeHand| {
                    g.mult += counter(g, id) as usize;
                })]
            }
            Self::Campfire(j) => {
                let id = j.instance_id;
                vec![
                    on_score(move |g: &mut Game, _hand: MadeHand| {
                        let x = 1.0 + counter(g, id) as f64;
                        xmult(g, x);
                    }),
                    // blind is None right after a boss is beaten (the ante has moved on)
                    on_round_end(move |g: &mut Game| {
                        if g.blind.is_none() {
                            if let Some(s) = g.joker_state_mut(id) {
                                s.counter = 0.0;
                            }
                        }
                    }),
                ]
            }
            Self::LoyaltyCard(j) => {
                let id = j.instance_id;
                vec![on_score(move |g: &mut Game, _hand: MadeHand| {
                    let played = add_counter(g, id, 1.0) as usize;
                    if played.is_multiple_of(6) {
                        xmult(g, 4.0);
                    }
                })]
            }
            Self::TurtleBean(j) => {
                let id = j.instance_id;
                vec![on_round_end(move |g: &mut Game| {
                    let left = crate::game::TURTLE_BEAN_SIZE as f32 - add_counter(g, id, 1.0);
                    if left <= 0.0 {
                        g.remove_joker(id);
                    }
                })]
            }
            Self::Seltzer(j) => {
                let id = j.instance_id;
                fn retrigger(_g: &mut Game, _card: Card, _pos: usize) -> usize {
                    1
                }
                vec![
                    Effects::TriggerCountPlayed(Arc::new(Mutex::new(retrigger))),
                    on_score(move |g: &mut Game, _hand: MadeHand| {
                        // House rule: 8 hands instead of 10.
                        if add_counter(g, id, 1.0) >= 8.0 {
                            g.remove_joker(id);
                        }
                    }),
                ]
            }
            _ => vec![],
        }
    }

    fn is_implemented(&self) -> bool {
        matches!(
            self,
            Self::ToDoList(_)
                | Self::DelayedGratification(_)
                | Self::GoldenJoker(_)
                | Self::Cloud9(_)
                | Self::Rocket(_)
                | Self::Satellite(_)
                | Self::Egg(_)
                | Self::GiftCard(_)
                | Self::Blackboard(_)
                | Self::Bootstraps(_)
                | Self::SeeingDouble(_)
                | Self::FlowerPot(_)
                | Self::Stuntman(_)
                | Self::Swashbuckler(_)
                | Self::Misprint(_)
                | Self::AncientJoker(_)
                | Self::TheIdol(_)
                | Self::Cavendish(_)
                | Self::GrosMichel(_)
                | Self::Triboulet(_)
                | Self::Throwback(_)
                | Self::Ramen(_)
                | Self::IceCream(_)
                | Self::Popcorn(_)
                | Self::Runner(_)
                | Self::SquareJoker(_)
                | Self::LuckyCat(_)
                | Self::Constellation(_)
                | Self::Hologram(_)
                | Self::Madness(_)
                | Self::Vampire(_)
                | Self::CeremonialDagger(_)
                | Self::FourFingers(_)
                | Self::Shortcut(_)
                | Self::SmearedJoker(_)
                | Self::Splash(_)
                | Self::Showman(_)
                | Self::OopsAllSixes(_)
                | Self::Seltzer(_)
                | Self::TheJoker(_)
                | Self::GreedyJoker(_)
                | Self::LustyJoker(_)
                | Self::WrathfulJoker(_)
                | Self::GluttonousJoker(_)
                | Self::JollyJoker(_)
                | Self::ZanyJoker(_)
                | Self::MadJoker(_)
                | Self::CrazyJoker(_)
                | Self::DrollJoker(_)
                | Self::SlyJoker(_)
                | Self::WilyJoker(_)
                | Self::CleverJoker(_)
                | Self::DeviousJoker(_)
                | Self::CraftyJoker(_)
                | Self::HalfJoker(_)
                | Self::JokerStencil(_)
                | Self::Banner(_)
                | Self::MysticSummit(_)
                | Self::Supernova(_)
                | Self::RideTheBus(_)
                | Self::CardSharp(_)
                | Self::Obelisk(_)
                | Self::WeeJoker(_)
                | Self::SpareTrousers(_)
                | Self::Fibonacci(_)
                | Self::ScaryFace(_)
                | Self::AbstractJoker(_)
                | Self::Pareidolia(_)
                | Self::EvenSteven(_)
                | Self::OddTodd(_)
                | Self::Scholar(_)
                | Self::BusinessCard(_)
                | Self::FacelessJoker(_)
                | Self::Baron(_)
                | Self::MidasMask(_)
                | Self::Photograph(_)
                | Self::ReservedParking(_)
                | Self::BaseballCard(_)
                | Self::Bull(_)
                | Self::WalkieTalkie(_)
                | Self::SmileyFace(_)
                | Self::GoldenTicket(_)
                | Self::Acrobat(_)
                | Self::RoughGem(_)
                | Self::Bloodstone(_)
                | Self::Arrowhead(_)
                | Self::OnyxAgate(_)
                | Self::ShootTheMoon(_)
                | Self::RaisedFist(_)
                | Self::TheDuo(_)
                | Self::TheTrio(_)
                | Self::TheFamily(_)
                | Self::TheOrder(_)
                | Self::TheTribe(_)
                | Self::StoneJoker(_)
                | Self::SteelJoker(_)
                | Self::BlueJoker(_)
                | Self::Erosion(_)
                | Self::DriversLicense(_)
                | Self::Mime(_)
                | Self::Dusk(_)
                | Self::Hack(_)
                | Self::SockAndBuskin(_)
                | Self::HangingChad(_)
                | Self::TradingCard(_)
                | Self::GreenJoker(_)
                | Self::HitTheRoad(_)
                | Self::Yorick(_)
                | Self::Castle(_)
                | Self::MailInRebate(_)
                | Self::Luchador(_)
                | Self::Chicot(_)
                | Self::Juggler(_)
                | Self::Drunkard(_)
                | Self::Troubadour(_)
                | Self::MerryAndy(_)
                | Self::Burglar(_)
                | Self::TurtleBean(_)
                | Self::MarbleJoker(_)
                | Self::Certificate(_)
                | Self::RiffRaff(_)
                | Self::Dna(_)
                | Self::SpaceJoker(_)
                | Self::SixthSense(_)
                | Self::BurntJoker(_)
                | Self::Hiker(_)
                | Self::LoyaltyCard(_)
                | Self::GlassJoker(_)
                | Self::Canio(_)
                | Self::ToTheMoon(_)
                | Self::FortuneTeller(_)
                | Self::RedCard(_)
                | Self::FlashCard(_)
                | Self::Campfire(_)
                | Self::Cartomancer(_)
                | Self::Vagabond(_)
                | Self::Superposition(_)
                | Self::Seance(_)
                | Self::EightBall(_)
                | Self::Hallucination(_)
        )
    }
}

/// Only returns jokers with real `effects()` behavior implemented - callers
/// (shop/pack generation) must never offer a not-yet-implemented joker to
/// the player. A free function rather than an inherent method since
/// `Jokers` is now a foreign type (orphan rule blocks inherent impls on it).
pub(crate) fn jokers_by_rarity(rarity: Rarity) -> Vec<Jokers> {
    Jokers::iter()
        .filter(|j| j.rarity() == rarity && j.is_implemented())
        .collect()
}

/// `Display` can't be implemented on `Jokers` directly (foreign trait +
/// foreign type both fail the orphan rule), so this free function stands in
/// for the old `impl fmt::Display for Jokers`.
pub fn joker_display(j: &Jokers) -> String {
    let edition = j.edition();
    let edition_str = if edition == Edition::Base {
        String::new()
    } else {
        format!(" [{:?}]", edition)
    };
    let stickers = j.stickers();
    let mut sticker_flags = Vec::new();
    if stickers.eternal {
        sticker_flags.push("Eternal");
    }
    if stickers.perishable {
        sticker_flags.push("Perishable");
    }
    if stickers.rental {
        sticker_flags.push("Rental");
    }
    let sticker_str = if sticker_flags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", sticker_flags.join(","))
    };
    format!(
        "{} [{}]{}{} {}",
        j.name(),
        j.rarity(),
        edition_str,
        sticker_str,
        j.desc()
    )
}

#[cfg(test)]
mod tests {
    use crate::card::{Card, Enhancement, Suit, Value};
    use crate::hand::SelectHand;
    use crate::stage::{Blind, Stage};
    use balatro_types::BossBlind;

    use super::*;

    // balatro_types::Jokers now defines all jokers but only a subset have
    // `effects()` behavior implemented. Shop/pack generation
    // must never offer joker that silently does nothing.
    #[test]
    fn test_exactly_140_jokers_implemented() {
        let count = Jokers::iter().filter(|j| j.is_implemented()).count();
        assert_eq!(count, 140);
    }

    #[test]
    fn test_jokers_by_rarity_never_returns_unimplemented() {
        for rarity in [
            Rarity::Common,
            Rarity::Uncommon,
            Rarity::Rare,
            Rarity::Legendary,
        ] {
            for j in jokers_by_rarity(rarity) {
                assert!(
                    j.is_implemented(),
                    "jokers_by_rarity({rarity}) returned unimplemented joker {}",
                    j.name()
                );
            }
        }
    }

    #[test]
    fn test_shop_joker_generation_never_produces_unimplemented() {
        use rand::SeedableRng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(42);
        let gen = crate::shop::JokerGenerator::new();
        for _ in 0..500 {
            let joker = gen.gen_joker(1, &[], &mut rng);
            assert!(
                joker.is_implemented(),
                "shop generated unimplemented joker {}",
                joker.name()
            );
        }
    }

    fn score_before_after_joker(joker: Jokers, hand: SelectHand, before: usize, after: usize) {
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };

        // First score without joker
        let score = g.calc_score(hand.best_hand().unwrap());
        assert_eq!(score, before);

        // Buy (and apply) the joker
        g.money += 1000; // Give adequate money to buy
        g.stage = Stage::Shop();
        g.shop.jokers.push(joker.clone());
        g.buy_joker(joker).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        // Second score with joker applied
        let score = g.calc_score(hand.best_hand().unwrap());
        assert_eq!(score, after);
    }

    #[test]
    fn test_the_joker() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        // Score Ace high without joker
        // High card (level 1) -> 5 chips, 1 mult
        // Played cards (1 ace) -> 11 chips
        // (5 + 11) * (1) = 16
        let before = 16;
        // Score Ace high with the Joker
        // High card (level 1) -> 5 chips, 1 mult
        // Played cards (1 ace) -> 11 chips
        // Joker (The Joker) -> 4 mult
        // (5 + 11) * (1 + 4) = 80
        let after = 80;

        let j = Jokers::TheJoker(TheJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_lusty_joker() {
        let ah = Card::new(Value::Ace, Suit::Heart);
        let ac = Card::new(Value::Ace, Suit::Club);
        let ad = Card::new(Value::Ace, Suit::Diamond);
        let hand = SelectHand::new(vec![ah, ah, ac, ad]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok (2 hearts) with joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // joker w/ 2 hearts = +6 mult
        // (60 + 44) * (7 + 6) = 1352
        let after = 1352;

        let j = Jokers::LustyJoker(LustyJoker::default());
        score_before_after_joker(j, hand, before, after)
    }

    #[test]
    fn test_greedy_joker() {
        let ah = Card::new(Value::Ace, Suit::Heart);
        let ad = Card::new(Value::Ace, Suit::Diamond);
        let hand = SelectHand::new(vec![ad, ad, ad, ah]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok (3 diamonds) with joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // joker w/ 3 diamonds = +9 mult
        // (60 + 44) * (7 + 9) = 1664
        let after = 1664;

        let j = Jokers::GreedyJoker(GreedyJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_wrathful_joker() {
        let asp = Card::new(Value::Ace, Suit::Spade);
        let ad = Card::new(Value::Ace, Suit::Diamond);
        let hand = SelectHand::new(vec![asp, ad, ad, ad]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok (1 spade) with joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // joker w/ 1 spade = +3 mult
        // (60 + 44) * (7 + 3) = 1040
        let after = 1040;

        let j = Jokers::WrathfulJoker(WrathfulJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_gluttonous_joker() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok (4 clubs) with joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // joker w/ 4 clubs = +12 mult
        // (60 + 44) * (7 + 12) = 1976
        let after = 1976;

        let j = Jokers::GluttonousJoker(GluttonousJoker::default());
        score_before_after_joker(j, hand, before, after)
    }

    #[test]
    fn test_jolly_joker() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok with joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // joker w/ pair = +8 mult
        // (60 + 44) * (7 + 8) = 1560
        let after = 1560;

        let j = Jokers::JollyJoker(JollyJoker::default());
        score_before_after_joker(j, hand, before, after)
    }

    #[test]
    fn test_zany_joker() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok with joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // joker w/ 3ok = +12 mult
        // (60 + 44) * (7 + 12) = 1976
        let after = 1976;

        let j = Jokers::ZanyJoker(ZanyJoker::default());
        score_before_after_joker(j, hand, before, after)
    }

    #[test]
    fn test_mad_joker() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let kc = Card::new(Value::King, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, kc, kc]);

        // Score two pair without joker
        // two pair (level 1) -> 20 chips, 2 mult
        // Played cards (2 ace, 2 king) -> 42 chips
        // (20 + 42) * (2) = 124
        let before = 124;
        let j = Jokers::MadJoker(MadJoker::default());
        // Score two pair with joker
        // two pair (level 1) -> 20 chips, 2 mult
        // Played cards (2 ace, 2 king) -> 42 chips
        // joker w/ two pair = +10 mult
        // (20 + 42) * (2 + 10) = 744
        let after = 744;

        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_crazy_joker() {
        let two = Card::new(Value::Two, Suit::Club);
        let three = Card::new(Value::Three, Suit::Club);
        let four = Card::new(Value::Four, Suit::Club);
        let five = Card::new(Value::Five, Suit::Club);
        let six = Card::new(Value::Six, Suit::Heart);
        let hand = SelectHand::new(vec![two, three, four, five, six]);

        // Score straight without joker
        // straight (level 1) -> 30 chips, 4 mult
        // Played cards (2, 3, 4, 5, 6) -> 20 chips
        // (20 + 30) * (4) = 200
        let before = 200;
        // Score straight with joker
        // straight (level 1) -> 30 chips, 4 mult
        // Played cards (2, 3, 4, 5, 6) -> 20 chips
        // joker w/ straight = +12 mult
        // (20 + 30) * (4 + 12) = 800
        let after = 800;

        let j = Jokers::CrazyJoker(CrazyJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_droll_joker() {
        let two = Card::new(Value::Two, Suit::Club);
        let three = Card::new(Value::Three, Suit::Club);
        let four = Card::new(Value::Four, Suit::Club);
        let five = Card::new(Value::Five, Suit::Club);
        let ten = Card::new(Value::Ten, Suit::Club);
        let hand = SelectHand::new(vec![two, three, four, five, ten]);

        // Score flush without joker
        // flush (level 1) -> 35 chips, 4 mult
        // Played cards (2, 3, 4, 5, 10) -> 24 chips
        // (24 + 35) * (4) = 236
        let before = 236;
        // Score flush with joker
        // flush (level 1) -> 35 chips, 4 mult
        // Played cards (2, 3, 4, 5, 10) -> 24 chips
        // joker w/ flush = +10 mult
        // (24 + 35) * (4 + 10) = 826
        let after = 826;

        let j = Jokers::DrollJoker(DrollJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_duo_with_pair() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok with joker (contains a pair)
        // joker w/ pair = X2 mult
        // (60 + 44) * (7 * 2) = 1456
        let after = 1456;

        let j = Jokers::TheDuo(TheDuo::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_duo_no_pair() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::TheDuo(TheDuo::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_trio_with_three_of_kind() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        let before = 728;
        // joker w/ three of a kind = X3 mult
        // (60 + 44) * (7 * 3) = 2184
        let after = 2184;

        let j = Jokers::TheTrio(TheTrio::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_trio_no_three_of_kind() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::TheTrio(TheTrio::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_family_with_four_of_kind() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        let before = 728;
        // joker w/ four of a kind = X4 mult
        // (60 + 44) * (7 * 4) = 2912
        let after = 2912;

        let j = Jokers::TheFamily(TheFamily::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_family_no_four_of_kind() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::TheFamily(TheFamily::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_order_with_straight() {
        let two = Card::new(Value::Two, Suit::Club);
        let three = Card::new(Value::Three, Suit::Club);
        let four = Card::new(Value::Four, Suit::Club);
        let five = Card::new(Value::Five, Suit::Club);
        let six = Card::new(Value::Six, Suit::Heart);
        let hand = SelectHand::new(vec![two, three, four, five, six]);

        // Score straight without joker
        // straight (level 1) -> 30 chips, 4 mult
        // Played cards (2, 3, 4, 5, 6) -> 20 chips
        // (20 + 30) * (4) = 200
        let before = 200;
        // joker w/ straight = X3 mult
        // (20 + 30) * (4 * 3) = 600
        let after = 600;

        let j = Jokers::TheOrder(TheOrder::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_order_no_straight() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::TheOrder(TheOrder::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_tribe_with_flush() {
        let two = Card::new(Value::Two, Suit::Club);
        let three = Card::new(Value::Three, Suit::Club);
        let four = Card::new(Value::Four, Suit::Club);
        let five = Card::new(Value::Five, Suit::Club);
        let ten = Card::new(Value::Ten, Suit::Club);
        let hand = SelectHand::new(vec![two, three, four, five, ten]);

        // Score flush without joker
        // flush (level 1) -> 35 chips, 4 mult
        // Played cards (2, 3, 4, 5, 10) -> 24 chips
        // (24 + 35) * (4) = 236
        let before = 236;
        // joker w/ flush = X2 mult
        // (24 + 35) * (4 * 2) = 472
        let after = 472;

        let j = Jokers::TheTribe(TheTribe::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_the_tribe_no_flush() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::TheTribe(TheTribe::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_stone_joker_counts_deck_and_discarded() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::StoneJoker(StoneJoker::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let mut deck_stone = Card::new(Value::Two, Suit::Diamond);
        deck_stone.enhancement = Some(Enhancement::Stone);
        g.deck.push(deck_stone);

        let mut discarded_stone = Card::new(Value::Three, Suit::Diamond);
        discarded_stone.enhancement = Some(Enhancement::Stone);
        g.discarded.push(discarded_stone);

        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 16);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // 2 Stone cards total (1 undrawn in deck, 1 already discarded) -> +50 chips
        // (5 + 11 + 50) * 1 = 66
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 66);
    }

    #[test]
    fn test_stone_joker_no_stone_cards() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::StoneJoker(StoneJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_steel_joker_counts_deck_and_discarded() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);
        let j = Jokers::SteelJoker(SteelJoker::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let mut deck_steel = Card::new(Value::Two, Suit::Diamond);
        deck_steel.enhancement = Some(Enhancement::Steel);
        g.deck.push(deck_steel);

        let mut discarded_steel = Card::new(Value::Three, Suit::Diamond);
        discarded_steel.enhancement = Some(Enhancement::Steel);
        g.discarded.push(discarded_steel);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * 7 = 728
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 728);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // 2 Steel cards total -> mult += floor(7 * 0.2 * 2) = 7 + 2 = 9
        // (60 + 44) * 9 = 936
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 936);
    }

    #[test]
    fn test_steel_joker_no_steel_cards() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        let before = 728;
        let after = 728;

        let j = Jokers::SteelJoker(SteelJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_blue_joker_excludes_drawn_cards() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::BlueJoker(BlueJoker::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        // simulate 10 cards already drawn out of the deck this round
        let drawn = g.deck.draw(10);
        g.available.extend(drawn);
        assert_eq!(g.deck.len(), 42);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // BlueJoker only counts the undrawn remainder (42), not the 10 held cards
        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // BlueJoker: +2 chips per remaining deck card = 42 * 2 = 84
        // (5 + 11 + 84) * 1 = 100
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 100);
    }

    #[test]
    fn test_blue_joker_fresh_deck() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        // Full 52-card deck untouched -> +2*52 = 104 chips
        // (5 + 11 + 104) * 1 = 120
        let before = 16;
        let after = 120;

        let j = Jokers::BlueJoker(BlueJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_erosion_with_deficit() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::Erosion(Erosion::default());

        let mut g = Game::default();
        // draw 10 cards into hand -- still owned this run, not a deficit
        let drawn = g.deck.draw(10);
        g.available.extend(drawn);
        // destroy exactly 1 card -- a genuine deficit of 1 below the 52-card starting size
        let victim = g.deck.cards()[0];
        g.destroy_card(victim.id);
        assert_eq!(g.full_deck().len(), 51);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // The 10 drawn cards are still owned (no deficit from those); only the
        // destroyed card counts -> deficit of 1 -> +4 mult
        // (5 + 11) * (1 + 4) = 80
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 80);
    }

    #[test]
    fn test_erosion_no_deficit() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::Erosion(Erosion::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_drivers_license_with_enough_enhanced_cards() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::DriversLicense(DriversLicense::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };

        // enhance 10 cards already in the deck
        let ids: Vec<usize> = g.deck.cards().iter().take(10).map(|c| c.id).collect();
        for id in ids {
            g.mutate_card(id, |c| c.enhancement = Some(Enhancement::Bonus));
        }

        // 6 more enhanced cards already discarded this round (not in the deck at all)
        for _ in 0..6 {
            let mut c = Card::new(Value::Two, Suit::Diamond);
            c.enhancement = Some(Enhancement::Bonus);
            g.discarded.push(c);
        }

        assert_eq!(
            g.full_deck()
                .iter()
                .filter(|c| c.enhancement.is_some())
                .count(),
            16
        );

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // 16 enhanced cards across deck+discarded (>= 16 threshold) -> X3 mult
        // (5 + 11) * (1 * 3) = 48
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 48);
    }

    #[test]
    fn test_drivers_license_not_enough_enhanced_cards() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::DriversLicense(DriversLicense::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_sly_joker() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok with joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // joker w/ pair = +50 chips
        // (60 + 44 + 50) * (7) = 1078
        let after = 1078;

        let j = Jokers::SlyJoker(SlyJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_wily_joker() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac, ac]);

        // Score 4ok without joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // (60 + 44) * (7) = 728
        let before = 728;
        // Score 4ok with joker
        // 4ok (level 1) -> 60 chips, 7 mult
        // Played cards (4 ace) -> 44 chips
        // joker w/ 3ok = +100 chips
        // (60 + 44 + 100) * (7) = 1428
        let after = 1428;

        let j = Jokers::WilyJoker(WilyJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_clever_joker() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let kc = Card::new(Value::King, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, kc, kc]);

        // Score two pair without joker
        // two pair (level 1) -> 20 chips, 2 mult
        // Played cards (2 ace, 2 king) -> 42 chips
        // (20 + 42) * (2) = 124
        let before = 124;
        // Score two pair with joker
        // two pair (level 1) -> 20 chips, 2 mult
        // Played cards (2 ace, 2 king) -> 42 chips
        // joker w/ two pair = +80 chips
        // (20 + 42 + 80) * (2) = 284
        let after = 284;

        let j = Jokers::CleverJoker(CleverJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_devious_joker() {
        let two = Card::new(Value::Two, Suit::Club);
        let three = Card::new(Value::Three, Suit::Club);
        let four = Card::new(Value::Four, Suit::Club);
        let five = Card::new(Value::Five, Suit::Club);
        let six = Card::new(Value::Six, Suit::Heart);
        let hand = SelectHand::new(vec![two, three, four, five, six]);

        // Score straight without joker
        // straight (level 1) -> 30 chips, 4 mult
        // Played cards (2, 3, 4, 5, 6) -> 20 chips
        // (20 + 30) * (4) = 200
        let before = 200;
        // Score straight with joker
        // straight (level 1) -> 30 chips, 4 mult
        // Played cards (2, 3, 4, 5, 6) -> 20 chips
        // joker w/ straight = +100 chips
        // (20 + 30 + 100) * (4) = 600
        let after = 600;

        let j = Jokers::DeviousJoker(DeviousJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_crafty_joker() {
        let two = Card::new(Value::Two, Suit::Club);
        let three = Card::new(Value::Three, Suit::Club);
        let four = Card::new(Value::Four, Suit::Club);
        let five = Card::new(Value::Five, Suit::Club);
        let ten = Card::new(Value::Ten, Suit::Club);
        let hand = SelectHand::new(vec![two, three, four, five, ten]);

        // Score flush without joker
        // flush (level 1) -> 35 chips, 4 mult
        // Played cards (2, 3, 4, 5, 10) -> 24 chips
        // (24 + 35) * (4) = 236
        let before = 236;
        // Score flush with joker
        // flush (level 1) -> 35 chips, 4 mult
        // Played cards (2, 3, 4, 5, 10) -> 24 chips
        // joker w/ flush = +80 chips
        // (24 + 35 + 80) * (4) = 556
        let after = 556;
        let j = Jokers::CraftyJoker(CraftyJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_half_joker() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ac, ac, ac]);

        // Score 3ok without joker
        // 3ok (level 1) -> 30 chips, 3 mult
        // Played cards (3 ace) -> 33 chips
        // (30 + 33) * 3 = 189
        let before = 189;
        // Score 3ok with joker
        // 3ok (level 1) -> 30 chips, 3 mult
        // Played cards (3 ace) -> 33 chips
        // joker w/ <=3 cards = +20 mult
        // (30 + 33) * (3 + 20) = 1449
        let after = 1449;

        let j = Jokers::HalfJoker(HalfJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_joker_stencil() {
        let ace = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ace]);
        let best = hand.best_hand().unwrap();

        // High card (level 1) -> 5 chips, 1 mult
        // Played cards (1 ace) -> 11 chips
        // (5 + 11) * 1 = 16
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        assert_eq!(g.calc_score(best.clone()), 16);

        // Stencil alone in 5 slots = 4 empty -> X4
        // (5 + 11) * (1 * 4) = 64
        let j = Jokers::JokerStencil(JokerStencil::default());
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 64);

        // Add another joker -> 3 empty -> X3
        let j2 = Jokers::Banner(Banner::default());
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j2.clone());
        g.buy_joker(j2).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        // (5 + 11 + 4*30) * (1 * 3) = 136 * 3 = 408
        assert_eq!(g.calc_score(best.clone()), 408);
    }

    #[test]
    fn test_banner_joker() {
        let ace = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ace]);
        let best = hand.best_hand().unwrap();
        let j = Jokers::Banner(Banner::default());

        // High card (level 1) -> 5 chips, 1 mult
        // Played cards (1 ace) -> 11 chips
        // (5 + 11) * (1) = 16
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        assert_eq!(g.calc_score(best.clone()), 16);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // Banner: 4 discards * 30 chips = +120
        // (5 + 11 + 120) * 1 = 136
        assert_eq!(g.calc_score(best.clone()), 136);

        g.discards_remaining = 0;
        // Banner: +0 chips
        // (5 + 11 + 0) * 1 = 16
        assert_eq!(g.calc_score(best.clone()), 16);
    }

    #[test]
    fn test_mystic_summit() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let best = hand.best_hand().unwrap();
        let j = Jokers::MysticSummit(MysticSummit::default());

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // (5 + 11) * 1 = 16
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        assert_eq!(g.calc_score(best.clone()), 16);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // discards = 4 (default), so Mystic Summit does NOT fire
        // (5 + 11) * 1 = 16
        assert_eq!(g.calc_score(best.clone()), 16);

        // Now set discards to 0 -> +15 mult
        g.discards_remaining = 0;
        // (5 + 11) * (1 + 15) = 16 * 16 = 256
        assert_eq!(g.calc_score(best.clone()), 256);
    }

    #[test]
    fn test_fibonacci() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let two = Card::new(Value::Two, Suit::Heart);
        let three = Card::new(Value::Three, Suit::Heart);
        let five = Card::new(Value::Five, Suit::Heart);
        let eight = Card::new(Value::Eight, Suit::Heart);
        let hand = SelectHand::new(vec![ace, two, three, five, eight]);
        let j = Jokers::Fibonacci(Fibonacci::default());

        // Flush (level 1): 35 chips, 4 mult
        // Played (5 cards): 11 + 2 + 3 + 5 + 8 = 29 chips
        // (35 + 29) * 4 = 256
        let before = 256;

        // Fibonacci: 1 ace, 1 two, 1 three, 1 five, 1 eight -> +8 mult each
        // (35 + 29) * (4 + 40) = 64 * 44 = 2816
        let after = 2816;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_scary_face() {
        let ace = Card::new(Value::Ace, Suit::Club);
        let king = Card::new(Value::King, Suit::Club);
        let queen = Card::new(Value::Queen, Suit::Spade);
        let jack = Card::new(Value::Jack, Suit::Heart);
        let ten = Card::new(Value::Ten, Suit::Diamond);
        let hand = SelectHand::new(vec![ace, jack, queen, king, ten]);
        let j = Jokers::ScaryFace(ScaryFace::default());

        // Straight (level 1): 30 chips, 4 mult
        // Played (5 cards): 11 + 10 + 10 + 10 + 10 = 51 chips
        // (30 + 51) * 4 = 324
        let before = 324;

        // Scary Face: jack, queen, king -> +30 chips each
        // (30 + 51 + 90) * 4 = 684
        let after = 684;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_abstract_joker() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let best = hand.best_hand().unwrap();

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // (5 + 11) * 1 = 16
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        assert_eq!(g.calc_score(best.clone()), 16);

        // Buy Abstract Joker -> 1 joker, +3 mult
        // (5 + 11) * (1 + 3) = 64
        g.money += 1000;
        g.stage = Stage::Shop();
        let aj = Jokers::AbstractJoker(AbstractJoker::default());
        g.shop.jokers.push(aj.clone());
        g.buy_joker(aj).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 64);

        // Buy Scary Face -> 2 jokers, +6 mult
        // (5 + 11) * (1 + 6) = 112
        g.money += 1000;
        g.stage = Stage::Shop();
        let sf = Jokers::ScaryFace(ScaryFace::default());
        g.shop.jokers.push(sf.clone());
        g.buy_joker(sf).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 112);
    }

    #[test]
    fn test_pareidolia_scary_face() {
        // Ace low straight: no natural face cards
        let ace = Card::new(Value::Ace, Suit::Club);
        let two = Card::new(Value::Two, Suit::Heart);
        let three = Card::new(Value::Three, Suit::Spade);
        let four = Card::new(Value::Four, Suit::Diamond);
        let five = Card::new(Value::Five, Suit::Club);
        let hand = SelectHand::new(vec![ace, two, three, four, five]);
        let best = hand.best_hand().unwrap();

        // Straight (level 1): 30 chips, 4 mult
        // Card chips: 11 + 2 + 3 + 4 + 5 = 25
        // (30 + 25) * 4 = 220
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        assert_eq!(g.calc_score(best.clone()), 220);

        // Add Scary Face: still no face cards, so still 220
        g.money += 1000;
        g.stage = Stage::Shop();
        let sf = Jokers::ScaryFace(ScaryFace::default());
        g.shop.jokers.push(sf.clone());
        g.buy_joker(sf).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 220);

        // Add Pareidolia: now all cards are face cards
        // Scary Face gives +30 chips × 5 = +150
        // (30 + 25 + 150) * 4 = 820
        g.money += 1000;
        g.stage = Stage::Shop();
        let p = Jokers::Pareidolia(Pareidolia::default());
        g.shop.jokers.push(p.clone());
        g.buy_joker(p).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 820);
    }

    #[test]
    fn test_even_steven() {
        let two = Card::new(Value::Two, Suit::Club);
        let four = Card::new(Value::Four, Suit::Club);
        let six = Card::new(Value::Six, Suit::Club);
        let eight = Card::new(Value::Eight, Suit::Club);
        let ten = Card::new(Value::Ten, Suit::Club);
        let hand = SelectHand::new(vec![two, four, six, eight, ten]);
        let j = Jokers::EvenSteven(EvenSteven::default());

        // Flush (level 1): 35 chips, 4 mult
        // Played (5 cards): 2 + 4 + 6 + 8 + 10 = 30 chips
        // (35 + 30) * 4 = 260
        let before = 260;

        // Even Steven: 5 even cards * +4 mult = +20 mult
        // (35 + 30) * (4 + 20) = 65 * 24 = 1560
        let after = 1560;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_even_steven_odd_cards() {
        let three = Card::new(Value::Three, Suit::Club);
        let five = Card::new(Value::Five, Suit::Club);
        let seven = Card::new(Value::Seven, Suit::Club);
        let nine = Card::new(Value::Nine, Suit::Club);
        let ace = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![three, five, seven, nine, ace]);
        let j = Jokers::EvenSteven(EvenSteven::default());

        // Flush (level 1): 35 chips, 4 mult
        // Played (5 cards): 3 + 5 + 7 + 9 + 11 = 35 chips
        // (35 + 35) * 4 = 280
        let before = 280;

        // Even Steven: 0 even cards -> no bonus
        let after = 280;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_odd_todd() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let three = Card::new(Value::Three, Suit::Heart);
        let five = Card::new(Value::Five, Suit::Heart);
        let seven = Card::new(Value::Seven, Suit::Heart);
        let nine = Card::new(Value::Nine, Suit::Heart);
        let hand = SelectHand::new(vec![ace, three, five, seven, nine]);
        let j = Jokers::OddTodd(OddTodd::default());

        // Flush (level 1): 35 chips, 4 mult
        // Played (5 cards): 11 + 3 + 5 + 7 + 9 = 35 chips
        // (35 + 35) * 4 = 280
        let before = 280;

        // Odd Todd: 5 odd cards * +31 chips = +155 chips
        // (35 + 35 + 155) * 4 = 225 * 4 = 900
        let after = 900;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_odd_todd_even_cards() {
        let two = Card::new(Value::Two, Suit::Club);
        let four = Card::new(Value::Four, Suit::Club);
        let six = Card::new(Value::Six, Suit::Club);
        let eight = Card::new(Value::Eight, Suit::Club);
        let ten = Card::new(Value::Ten, Suit::Club);
        let hand = SelectHand::new(vec![two, four, six, eight, ten]);
        let j = Jokers::OddTodd(OddTodd::default());

        // Flush (level 1): 35 chips, 4 mult
        // Played (5 cards): 2 + 4 + 6 + 8 + 10 = 30 chips
        // (35 + 30) * 4 = 260
        let before = 260;

        // Odd Todd: 0 odd cards -> no bonus
        let after = 260;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_even_steven_pareidolia_disqualifies_even_cards() {
        // High Card Two, alone: (5 + 2) * 1 = 7
        // + EvenSteven: Two is even -> +4 mult: (5 + 2) * (1 + 4) = 35
        // + Pareidolia: Two now counts as a face card, so no longer "even": back to 7
        let two = Card::new(Value::Two, Suit::Heart);
        let hand = SelectHand::new(vec![two]);

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let best = hand.best_hand().unwrap();
        assert_eq!(g.calc_score(best.clone()), 7);

        g.money += 1000;
        g.stage = Stage::Shop();
        let es = Jokers::EvenSteven(EvenSteven::default());
        g.shop.jokers.push(es.clone());
        g.buy_joker(es).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 35);

        g.money += 1000;
        g.stage = Stage::Shop();
        let p = Jokers::Pareidolia(Pareidolia::default());
        g.shop.jokers.push(p.clone());
        g.buy_joker(p).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 7);
    }

    #[test]
    fn test_odd_todd_pareidolia_disqualifies_odd_cards() {
        // High Card Three, alone: (5 + 3) * 1 = 8
        // + OddTodd: Three is odd -> +31 chips: (5 + 3 + 31) * 1 = 39
        // + Pareidolia: Three now counts as a face card, so no longer "odd": back to 8
        let three = Card::new(Value::Three, Suit::Heart);
        let hand = SelectHand::new(vec![three]);

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let best = hand.best_hand().unwrap();
        assert_eq!(g.calc_score(best.clone()), 8);

        g.money += 1000;
        g.stage = Stage::Shop();
        let ot = Jokers::OddTodd(OddTodd::default());
        g.shop.jokers.push(ot.clone());
        g.buy_joker(ot).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 39);

        g.money += 1000;
        g.stage = Stage::Shop();
        let p = Jokers::Pareidolia(Pareidolia::default());
        g.shop.jokers.push(p.clone());
        g.buy_joker(p).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 8);
    }

    #[test]
    fn test_scholar() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace, ace]);
        let j = Jokers::Scholar(Scholar::default());

        // Pair (level 1): 10 chips, 2 mult
        // Played (2 aces): 2 * 11 = 22 chips
        // (10 + 22) * 2 = 64
        let before = 64;

        // Scholar: 2 aces * (+20 chips, +4 mult) = +40 chips, +8 mult
        // (10 + 22 + 40) * (2 + 8) = 72 * 10 = 720
        let after = 720;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_scholar_no_aces() {
        let king = Card::new(Value::King, Suit::Club);
        let hand = SelectHand::new(vec![king]);
        let j = Jokers::Scholar(Scholar::default());

        // High card (level 1): 5 chips, 1 mult
        // Played (1 king): 10 chips
        // (5 + 10) * 1 = 15
        let before = 15;

        // Scholar: 0 aces -> no bonus
        let after = 15;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_business_card_no_face_cards() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace, ace]);
        let j = Jokers::BusinessCard(BusinessCard::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let score = g.calc_score(hand.best_hand().unwrap());
        assert_eq!(score, 64);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let money_before = g.money;
        g.calc_score(hand.best_hand().unwrap());
        assert_eq!(g.money, money_before);
    }

    #[test]
    fn test_business_card_face_cards() {
        let king = Card::new(Value::King, Suit::Heart);
        let queen = Card::new(Value::Queen, Suit::Heart);
        let jack = Card::new(Value::Jack, Suit::Heart);
        let hand = SelectHand::new(vec![king, queen, jack]);
        let j = Jokers::BusinessCard(BusinessCard::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.calc_score(hand.best_hand().unwrap());

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let mut saw_increase = false;
        for _ in 0..100 {
            g.money = 1000;
            g.calc_score(hand.best_hand().unwrap());
            if g.money > 1000 {
                saw_increase = true;
                break;
            }
        }
        assert!(saw_increase, "Business Card should sometimes give money");
    }

    #[test]
    fn test_faceless_joker() {
        let j = Jokers::FacelessJoker(FacelessJoker::default());

        let mut g = Game::default();
        g.start();
        g.stage = Stage::Blind(Blind::Small);
        g.blind = Some(Blind::Small);
        g.deal();

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        g.available.empty();
        let cards = vec![
            Card::new(Value::King, Suit::Heart),
            Card::new(Value::Queen, Suit::Heart),
            Card::new(Value::Jack, Suit::Heart),
            Card::new(Value::Two, Suit::Heart),
            Card::new(Value::Three, Suit::Heart),
        ];
        g.available.extend(cards.clone());
        for card in &cards {
            g.available.select_card(*card).expect("can select");
        }
        assert_eq!(g.available.selected().len(), 5);

        g.discard_selected().expect("can discard");
        assert_eq!(g.money, 1001);
    }

    #[test]
    fn test_faceless_joker_few_cards() {
        let j = Jokers::FacelessJoker(FacelessJoker::default());

        let mut g = Game::default();
        g.start();
        g.stage = Stage::Blind(Blind::Small);
        g.blind = Some(Blind::Small);
        g.deal();

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // five cards but only two faces: no payout
        g.available.empty();
        let cards = vec![
            Card::new(Value::King, Suit::Heart),
            Card::new(Value::Queen, Suit::Heart),
            Card::new(Value::Two, Suit::Heart),
            Card::new(Value::Three, Suit::Heart),
            Card::new(Value::Four, Suit::Heart),
        ];
        g.available.extend(cards.clone());
        for card in &cards {
            g.available.select_card(*card).expect("can select");
        }
        assert_eq!(g.available.selected().len(), 5);

        g.discard_selected().expect("can discard");
        assert_eq!(g.money, 996);
    }

    #[test]
    fn test_baron() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace, ace]);
        let j = Jokers::Baron(Baron::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![
            Card::new(Value::King, Suit::Club),
            Card::new(Value::King, Suit::Spade),
        ]);
        let best = hand.best_hand().unwrap();

        // Pair (level 1): 10 chips, 2 mult
        // Played (2 aces): 22 chips
        // (10 + 22) * 2 = 64
        assert_eq!(g.calc_score(best.clone()), 64);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // Baron: 2 kings -> 2 * 1.5 = 3, then 3 * 1.5 = 4 (truncated)
        // (10 + 22) * (2 * 1.5 * 1.5) = 32 * 4 = 128
        assert_eq!(g.calc_score(best.clone()), 128);
    }

    #[test]
    fn test_baron_no_kings() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace, ace]);
        let j = Jokers::Baron(Baron::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![
            Card::new(Value::Queen, Suit::Club),
            Card::new(Value::Jack, Suit::Spade),
        ]);
        let best = hand.best_hand().unwrap();

        // Pair (level 1): 10 chips, 2 mult
        // Played (2 aces): 22 chips
        // (10 + 22) * 2 = 64
        assert_eq!(g.calc_score(best.clone()), 64);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // Baron: 0 kings -> no bonus
        assert_eq!(g.calc_score(best.clone()), 64);
    }

    #[test]
    fn test_midas_mask() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace, ace]);
        let j = Jokers::MidasMask(MidasMask::default());

        // Pair (level 1): 10 chips, 2 mult
        // Played (2 aces): 22 chips
        // (10 + 22) * 2 = 64
        let before = 64;

        // Aces aren't face cards, so Midas Mask doesn't touch them -> same score
        let after = 64;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_midas_mask_converts_played_face_card_to_gold() {
        let king = Card::new(Value::King, Suit::Heart);

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![king]);

        g.money += 1000;
        g.stage = Stage::Shop();
        let j = Jokers::MidasMask(MidasMask::default());
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let hand = SelectHand::new(vec![king]);
        g.calc_score(hand.best_hand().unwrap());

        // the enhancement must persist onto the real card, not just the
        // transient MadeHand used for this scoring pass
        let scored = g.available.cards().into_iter().find(|c| c.id == king.id);
        assert_eq!(scored.unwrap().enhancement, Some(Enhancement::Gold));
    }

    #[test]
    fn test_midas_mask_pareidolia_converts_non_face_card_to_gold() {
        let two = Card::new(Value::Two, Suit::Heart);

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![two]);

        g.money += 1000;
        g.stage = Stage::Shop();
        let mm = Jokers::MidasMask(MidasMask::default());
        g.shop.jokers.push(mm.clone());
        g.buy_joker(mm).unwrap();
        let p = Jokers::Pareidolia(Pareidolia::default());
        g.shop.jokers.push(p.clone());
        g.buy_joker(p).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let hand = SelectHand::new(vec![two]);
        g.calc_score(hand.best_hand().unwrap());

        let scored = g.available.cards().into_iter().find(|c| c.id == two.id);
        assert_eq!(scored.unwrap().enhancement, Some(Enhancement::Gold));
    }

    #[test]
    fn test_midas_mask_does_not_convert_unscored_kicker() {
        let king1 = Card::new(Value::King, Suit::Heart);
        let king2 = Card::new(Value::King, Suit::Spade);
        let queen = Card::new(Value::Queen, Suit::Diamond);

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![king1, king2, queen]);

        g.money += 1000;
        g.stage = Stage::Shop();
        let j = Jokers::MidasMask(MidasMask::default());
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // Pair of Kings + Queen kicker: only the pair is scored, the queen
        // kicker never scores and so should stay unenhanced
        let hand = SelectHand::new(vec![king1, king2, queen]);
        g.calc_score(hand.best_hand().unwrap());

        let cards = g.available.cards();
        let scored_king = cards.iter().find(|c| c.id == king1.id).unwrap();
        let kicker_queen = cards.iter().find(|c| c.id == queen.id).unwrap();
        assert_eq!(scored_king.enhancement, Some(Enhancement::Gold));
        assert_eq!(kicker_queen.enhancement, None);
    }

    #[test]
    fn test_photograph() {
        let king = Card::new(Value::King, Suit::Heart);
        let hand = SelectHand::new(vec![king]);
        let j = Jokers::Photograph(Photograph::default());

        // High card (level 1): 5 chips, 1 mult
        // Played (1 king): 10 chips
        // (5 + 10) * 1 = 15
        let before = 15;

        // Photograph: 1 face card -> X2 mult
        // (5 + 10) * (1 * 2) = 30
        let after = 30;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_photograph_no_face() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::Photograph(Photograph::default());

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // (5 + 11) * 1 = 16
        let before = 16;

        // Photograph: 0 face cards -> no bonus
        let after = 16;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_reserved_parking() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::ReservedParking(ReservedParking::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![
            Card::new(Value::King, Suit::Club),
            Card::new(Value::Queen, Suit::Spade),
            Card::new(Value::Jack, Suit::Heart),
        ]);
        let best = hand.best_hand().unwrap();
        g.calc_score(best.clone());

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let mut saw_increase = false;
        for _ in 0..100 {
            g.money = 994;
            g.calc_score(best.clone());
            if g.money > 994 {
                saw_increase = true;
                break;
            }
        }
        assert!(saw_increase, "Reserved Parking should sometimes give money");
    }

    #[test]
    fn test_reserved_parking_no_face() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::ReservedParking(ReservedParking::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![
            Card::new(Value::Ace, Suit::Club),
            Card::new(Value::Two, Suit::Spade),
        ]);
        let best = hand.best_hand().unwrap();
        g.calc_score(best.clone());

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let money_before = g.money;
        g.calc_score(best.clone());
        assert_eq!(g.money, money_before);
    }

    #[test]
    fn test_reserved_parking_pareidolia_counts_non_face_cards() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let rp = Jokers::ReservedParking(ReservedParking::default());
        let p = Jokers::Pareidolia(Pareidolia::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![
            Card::new(Value::Ace, Suit::Club),
            Card::new(Value::Two, Suit::Spade),
        ]);
        let best = hand.best_hand().unwrap();
        g.calc_score(best.clone());

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(rp.clone());
        g.buy_joker(rp).unwrap();
        g.shop.jokers.push(p.clone());
        g.buy_joker(p).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let mut saw_increase = false;
        for _ in 0..100 {
            g.money = 994;
            g.calc_score(best.clone());
            if g.money > 994 {
                saw_increase = true;
                break;
            }
        }
        assert!(
            saw_increase,
            "Pareidolia should make non-face held cards count for Reserved Parking"
        );
    }

    #[test]
    fn test_baseball_card() {
        let ten = Card::new(Value::Ten, Suit::Heart);
        let hand = SelectHand::new(vec![ten, ten]);
        let best = hand.best_hand().unwrap();

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };

        // Pair (level 1): 10 chips, 2 mult
        // Played (2 tens): 20 chips
        // (10 + 20) * 2 = 60
        assert_eq!(g.calc_score(best.clone()), 60);

        // Buy 2 uncommon jokers (MidasMask, Pareidolia) and BaseballCard
        let midas = Jokers::MidasMask(MidasMask::default());
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(midas.clone());
        g.buy_joker(midas).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        g.calc_score(best.clone());

        let pareidolia = Jokers::Pareidolia(Pareidolia::default());
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(pareidolia.clone());
        g.buy_joker(pareidolia).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        g.calc_score(best.clone());

        let bb = Jokers::BaseballCard(BaseballCard::default());
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(bb.clone());
        g.buy_joker(bb).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // BaseballCard: 2 uncommon * X1.5
        // (10 + 20) * (2 * 1.5 * 1.5) = 30 * 4 = 120
        assert_eq!(g.calc_score(best.clone()), 120);
    }

    #[test]
    fn test_baseball_card_no_uncommon() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let best = hand.best_hand().unwrap();

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };

        // Buy BaseballCard with no uncommon jokers
        let bb = Jokers::BaseballCard(BaseballCard::default());
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(bb.clone());
        g.buy_joker(bb).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // (5 + 11) * 1 = 16
        assert_eq!(g.calc_score(best.clone()), 16);
    }

    #[test]
    fn test_bull() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::Bull(Bull::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            money: 100,
            ..Default::default()
        };
        let best = hand.best_hand().unwrap();

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // (5 + 11) * 1 = 16
        assert_eq!(g.calc_score(best.clone()), 16);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // Bull: (100 + 1000 - 6) * 2 = 1094 * 2 = 2188 chips
        // (5 + 11 + 2188) * 1 = 2204
        assert_eq!(g.calc_score(best.clone()), 2204);
    }

    #[test]
    fn test_bull_no_money() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::Bull(Bull::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let best = hand.best_hand().unwrap();

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // (5 + 11) * 1 = 16
        assert_eq!(g.calc_score(best.clone()), 16);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        g.money = 0;

        // Bull: 0 * 2 = 0 chips
        // (5 + 11) * 1 = 16
        assert_eq!(g.calc_score(best.clone()), 16);
    }

    #[test]
    fn test_walkie_talkie() {
        let ten = Card::new(Value::Ten, Suit::Heart);
        let hand = SelectHand::new(vec![ten, ten]);
        let j = Jokers::WalkieTalkie(WalkieTalkie::default());

        // Pair (level 1): 10 chips, 2 mult
        // Played (2 tens): 20 chips
        // (10 + 20) * 2 = 60
        let before = 60;

        // WalkieTalkie: 2 tens * (+10 chips, +4 mult) = +20 chips, +8 mult
        // (10 + 20 + 20) * (2 + 8) = 50 * 10 = 500
        let after = 500;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_walkie_talkie_other_cards() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::WalkieTalkie(WalkieTalkie::default());

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // (5 + 11) * 1 = 16
        let before = 16;

        // WalkieTalkie: 0 tens or fours -> no bonus
        let after = 16;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_smiley_face() {
        let king = Card::new(Value::King, Suit::Heart);
        let king2 = Card::new(Value::King, Suit::Diamond);
        let hand = SelectHand::new(vec![king, king2]);
        let j = Jokers::SmileyFace(SmileyFace::default());

        // Pair (level 1): 10 chips, 2 mult
        // Played (2 kings): 10 + 10 = 20 chips
        // (10 + 20) * 2 = 60
        let before = 60;

        // Smiley Face: 2 face cards * +5 mult = +10 mult
        // (10 + 20) * (2 + 10) = 30 * 12 = 360
        let after = 360;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_smiley_face_no_face() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::SmileyFace(SmileyFace::default());

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // (5 + 11) * 1 = 16
        let before = 16;

        // Smiley Face: 0 face cards -> no bonus
        let after = 16;
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_golden_ticket_no_gold() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace, ace]);
        let j = Jokers::GoldenTicket(GoldenTicket::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let score = g.calc_score(hand.best_hand().unwrap());
        assert_eq!(score, 64);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let money_before = g.money;
        g.calc_score(hand.best_hand().unwrap());
        assert_eq!(g.money, money_before);
    }

    #[test]
    fn test_golden_ticket_with_gold() {
        let mut ace = Card::new(Value::Ace, Suit::Heart);
        ace.enhancement = Some(Enhancement::Gold);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::GoldenTicket(GoldenTicket::default());

        let mut g = Game::default();
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let money_before = g.money;
        g.calc_score(hand.best_hand().unwrap());
        assert_eq!(g.money, money_before + 4);
    }

    #[test]
    fn test_acrobat_final_hand() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::Acrobat(Acrobat::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.calc_score(hand.best_hand().unwrap());

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // Final hand: plays == 0
        g.plays = 0;
        // High card ace: (5 + 11) * 1 = 16
        // Acrobat X3: 16 * 3 = 48
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 48);
    }

    #[test]
    fn test_acrobat_not_final_hand() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::Acrobat(Acrobat::default());

        let mut g = Game::default();
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // Not final hand: plays > 0
        g.plays = 1;
        // High card ace: (5 + 11) * 1 = 16
        // Acrobat: no bonus
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 16);
    }

    #[test]
    fn test_rough_gem_no_diamonds() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace, ace]);
        let j = Jokers::RoughGem(RoughGem::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.calc_score(hand.best_hand().unwrap());

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let money_before = g.money;
        g.calc_score(hand.best_hand().unwrap());
        assert_eq!(g.money, money_before);
    }

    #[test]
    fn test_rough_gem_with_diamonds() {
        let dia1 = Card::new(Value::Ace, Suit::Diamond);
        let dia2 = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![dia1, dia2]);
        let j = Jokers::RoughGem(RoughGem::default());

        let mut g = Game::default();
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let money_before = g.money;
        g.calc_score(hand.best_hand().unwrap());
        assert_eq!(g.money, money_before + 1);
    }

    #[test]
    fn test_bloodstone_no_hearts() {
        let ace = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::Bloodstone(Bloodstone::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.calc_score(hand.best_hand().unwrap());

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // High card club: (5 + 11) * 1 = 16, no hearts -> no Xmult
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 16);
    }

    #[test]
    fn test_bloodstone_with_hearts() {
        let heart = Card::new(Value::Ace, Suit::Heart);
        let heart2 = Card::new(Value::Ace, Suit::Diamond);
        let hand = SelectHand::new(vec![heart, heart2]);
        let j = Jokers::Bloodstone(Bloodstone::default());

        let mut g = Game::default();
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // Pair of aces (level 1): 10 chips, 2 mult
        // Played: Ace heart (11 chips) + Ace diamond (11 chips) = 22 chips
        // (10 + 22) * 2 = 64
        // With Bloodstone: 1 heart card, 50% chance X1.5
        // Expected: sometimes 64, sometimes 96
        let mut saw_increase = false;
        let mut saw_no_increase = false;
        for _ in 0..50 {
            let score = g.calc_score(hand.best_hand().unwrap());
            if score == 96 {
                saw_increase = true;
            } else if score == 64 {
                saw_no_increase = true;
            }
        }
        assert!(saw_increase, "Bloodstone should sometimes Xmult");
        assert!(saw_no_increase, "Bloodstone should sometimes not Xmult");
    }

    #[test]
    fn test_arrowhead_with_spades() {
        let ace = Card::new(Value::Ace, Suit::Spade);
        let hand = SelectHand::new(vec![ace]);

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace spade): 11 chips
        // (5 + 11) * 1 = 16
        let before = 16;
        // Arrowhead: +50 chips for the spade
        // (5 + 11 + 50) * 1 = 66
        let after = 66;

        let j = Jokers::Arrowhead(Arrowhead::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_arrowhead_no_spades() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::Arrowhead(Arrowhead::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_onyx_agate_with_clubs() {
        let ace = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        // (5 + 11) * (1 + 7) = 128
        let after = 128;

        let j = Jokers::OnyxAgate(OnyxAgate::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_onyx_agate_no_clubs() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);

        let before = 16;
        let after = 16;

        let j = Jokers::OnyxAgate(OnyxAgate::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_shoot_the_moon_with_held_queen() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::ShootTheMoon(ShootTheMoon::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available
            .extend(vec![Card::new(Value::Queen, Suit::Spade)]);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // Held Queen: +13 mult
        // (5 + 11) * (1 + 13) = 224
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 224);
    }

    #[test]
    fn test_shoot_the_moon_no_held_queen() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::ShootTheMoon(ShootTheMoon::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // No held cards -> no bonus; (5 + 11) * 1 = 16
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 16);
    }

    #[test]
    fn test_raised_fist_uses_lowest_held_card() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::RaisedFist(RaisedFist::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.available.extend(vec![
            Card::new(Value::Two, Suit::Club),
            Card::new(Value::King, Suit::Spade),
        ]);

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // High card (level 1): 5 chips, 1 mult
        // Played (1 ace): 11 chips
        // Lowest held card: Two (2 chips) -> +4 mult
        // (5 + 11) * (1 + 4) = 80
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 80);
    }

    #[test]
    fn test_raised_fist_no_held_cards() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::RaisedFist(RaisedFist::default());

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };

        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // No held cards -> no bonus; (5 + 11) * 1 = 16
        assert_eq!(g.calc_score(hand.best_hand().unwrap()), 16);
    }

    #[test]
    fn test_wild_counts_for_suit_jokers() {
        // Two Aces so they form a Pair, one is Wild (Spade but counts as all suits)
        let mut wild = Card::new(Value::Ace, Suit::Spade);
        wild.enhancement = Some(Enhancement::Wild);
        let heart = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![heart, wild]);

        // Pair (level 1): 10 chips, 2 mult
        // Played: Ace (11) + Ace (11) = 22 chips
        // (10 + 22) * 2 = 64
        let before = 64;

        // LustyJoker: heart (1) + wild-as-heart (1) = 2 hearts -> +6 mult
        // (10 + 22) * (2 + 6) = 32 * 8 = 256
        let after = 256;
        let j = Jokers::LustyJoker(LustyJoker::default());
        score_before_after_joker(j, hand, before, after);
    }

    #[test]
    fn test_wild_counts_for_rough_gem() {
        let mut wild = Card::new(Value::Ace, Suit::Heart);
        wild.enhancement = Some(Enhancement::Wild);
        let hand = SelectHand::new(vec![wild]);

        let j = Jokers::RoughGem(RoughGem::default());
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let money_before = g.money;
        g.calc_score(hand.best_hand().unwrap());
        assert_eq!(
            g.money,
            money_before + 1,
            "Wild should count as Diamond for RoughGem"
        );
    }

    #[test]
    fn test_hanging_chad_buy_flow() {
        // High Card Ace, alone -> first (only) card retriggers once.
        // before: (5 + 11) * 1 = 16; after: (5 + 11*2) * 1 = 27
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]);
        let j = Jokers::HangingChad(HangingChad::default());
        score_before_after_joker(j, hand, 16, 27);
    }

    #[test]
    fn test_hanging_chad_skips_unscored_leading_kicker() {
        // Pair of Kings with an unmatched Queen kicker played first. The Queen
        // never scores, so "first played card used in scoring" must resolve
        // to the first King, not the Queen.
        // Pair (level 1): 10 chips, 2 mult. Kings score 10 chips each.
        // before: (10 + 10 + 10) * 2 = 60
        // after: both Kings are the 1st and 2nd scoring cards, one retrigger each:
        // (10 + 10*2 + 10*2) * 2 = 100
        let queen = Card::new(Value::Queen, Suit::Diamond);
        let king1 = Card::new(Value::King, Suit::Heart);
        let king2 = Card::new(Value::King, Suit::Spade);
        let hand = SelectHand::new(vec![queen, king1, king2]);
        let j = Jokers::HangingChad(HangingChad::default());
        score_before_after_joker(j, hand, 60, 100);
    }

    #[test]
    fn test_hack_buy_flow() {
        // High Card Three, alone -> retriggers since 3 is in 2-5.
        // before: (5 + 3) * 1 = 8; after: (5 + 3 + 3) * 1 = 11
        let three = Card::new(Value::Three, Suit::Heart);
        let hand = SelectHand::new(vec![three]);
        let j = Jokers::Hack(Hack::default());
        score_before_after_joker(j, hand, 8, 11);
    }

    #[test]
    fn test_sock_and_buskin_buy_flow() {
        // High Card Jack, alone -> retriggers since Jack is a face card.
        // before: (5 + 10) * 1 = 15; after: (5 + 10 + 10) * 1 = 25
        let jack = Card::new(Value::Jack, Suit::Heart);
        let hand = SelectHand::new(vec![jack]);
        let j = Jokers::SockAndBuskin(SockAndBuskin::default());
        score_before_after_joker(j, hand, 15, 25);
    }

    #[test]
    fn test_sock_and_buskin_pareidolia_retriggers_non_face_card() {
        // High Card Two, alone. Two isn't a face card, so SockAndBuskin alone
        // doesn't retrigger it. Once Pareidolia is also owned, it should.
        // no jokers: (5 + 2) * 1 = 7
        // + SockAndBuskin only: still 7 (not a face card)
        // + Pareidolia: (5 + 2*2) * 1 = 9 (now retriggers once)
        let two = Card::new(Value::Two, Suit::Heart);
        let hand = SelectHand::new(vec![two]);

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let best = hand.best_hand().unwrap();
        assert_eq!(g.calc_score(best.clone()), 7);

        g.money += 1000;
        g.stage = Stage::Shop();
        let sb = Jokers::SockAndBuskin(SockAndBuskin::default());
        g.shop.jokers.push(sb.clone());
        g.buy_joker(sb).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 7);

        g.money += 1000;
        g.stage = Stage::Shop();
        let p = Jokers::Pareidolia(Pareidolia::default());
        g.shop.jokers.push(p.clone());
        g.buy_joker(p).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(g.calc_score(best.clone()), 9);
    }

    #[test]
    fn test_multiple_retrigger_jokers_stack() {
        // High Card Three, alone. Three qualifies for Hack (2-5)
        // and (with Pareidolia active) also for SockAndBuskin.
        // HangingChad adds a third trigger source.
        // Each trigger re-scores card's chip value (3), so total
        // trigger count directly multiplies.
        let three = Card::new(Value::Three, Suit::Heart);
        let hand = SelectHand::new(vec![three]);

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let best = hand.best_hand().unwrap();
        // no jokers: (5 + 3) * 1 = 8
        assert_eq!(g.calc_score(best.clone()), 8);

        g.money += 1000;
        g.stage = Stage::Shop();
        let hack = Jokers::Hack(Hack::default());
        g.shop.jokers.push(hack.clone());
        g.buy_joker(hack).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        // + Hack: 2 triggers (base 1 + Hack's 1) -> (5 + 3*2) * 1 = 11
        assert_eq!(g.calc_score(best.clone()), 11);

        g.money += 1000;
        g.stage = Stage::Shop();
        let sb = Jokers::SockAndBuskin(SockAndBuskin::default());
        g.shop.jokers.push(sb.clone());
        g.buy_joker(sb).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        // + SockAndBuskin, no Pareidolia yet: Three isn't a face card -> unchanged
        assert_eq!(g.calc_score(best.clone()), 11);

        g.money += 1000;
        g.stage = Stage::Shop();
        let p = Jokers::Pareidolia(Pareidolia::default());
        g.shop.jokers.push(p.clone());
        g.buy_joker(p).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        // + Pareidolia: SockAndBuskin's check now passes too -> 3 triggers
        // (base 1 + Hack 1 + SockAndBuskin 1) -> (5 + 3*3) * 1 = 14
        assert_eq!(g.calc_score(best.clone()), 14);

        g.money += 1000;
        g.stage = Stage::Shop();
        let hc = Jokers::HangingChad(HangingChad::default());
        g.shop.jokers.push(hc.clone());
        g.buy_joker(hc).unwrap();
        g.stage = Stage::Blind(Blind::Small);
        // + HangingChad: card is first -> +1 more -> 4 triggers total
        // (5 + 3*4) * 1 = 17
        assert_eq!(g.calc_score(best.clone()), 17);
    }

    #[test]
    fn test_mime_buy_flow_retriggers_held_steel() {
        // Same shape/numbers as test_seal_red_retrigger_steel_held (game.rs):
        // mult 2 -> 3 (floor(2*1.5)) -> 4 (floor(3*1.5)); score = 30 * 4 = 120
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        let king1 = Card::new(Value::King, Suit::Heart);
        let king2 = Card::new(Value::King, Suit::Diamond);
        let mut steel_king = Card::new(Value::King, Suit::Spade);
        steel_king.enhancement = Some(Enhancement::Steel);
        g.available.extend(vec![steel_king]);
        let hand = SelectHand::new(vec![king1, king2]).best_hand().unwrap();

        let score = g.calc_score(hand.clone());
        assert_eq!(score, 90);

        g.money += 1000;
        g.stage = Stage::Shop();
        let j = Jokers::Mime(Mime::default());
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let score = g.calc_score(hand);
        assert_eq!(score, 120);
    }

    #[test]
    fn test_dusk_buy_flow_retriggers_final_hand() {
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.plays = 0;
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();

        let score = g.calc_score(hand.clone());
        assert_eq!(score, 16);

        g.money += 1000;
        g.stage = Stage::Shop();
        let j = Jokers::Dusk(Dusk::default());
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let score = g.calc_score(hand);
        assert_eq!(score, 27);
    }

    #[test]
    fn test_supernova_scales_with_hand_type_plays_this_run() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap(); // HighCard

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let j = Jokers::Supernova(Supernova::default());
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // 1st play of HighCard this run: planetarium plays 0 -> 1, +1 mult
        // (5 + 11) * (1 + 1) = 32
        assert_eq!(g.calc_score(hand.clone()), 32);
        // 2nd play of HighCard this run: plays 1 -> 2, +2 mult
        // (5 + 11) * (1 + 2) = 48
        assert_eq!(g.calc_score(hand), 48);
    }

    #[test]
    fn test_ride_the_bus_resets_on_scoring_face_card() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let no_face_hand = SelectHand::new(vec![ace]).best_hand().unwrap();

        let king = Card::new(Value::King, Suit::Heart);
        let face_hand = SelectHand::new(vec![king]).best_hand().unwrap();

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let j = Jokers::RideTheBus(RideTheBus::default());
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // no face card: streak 0 -> 1, +1 mult -> (5 + 11) * (1 + 1) = 32
        assert_eq!(g.calc_score(no_face_hand.clone()), 32);
        // no face card again: streak 1 -> 2, +2 mult -> (5 + 11) * (1 + 2) = 48
        assert_eq!(g.calc_score(no_face_hand), 48);
        // scoring face card resets the streak, no bonus this hand
        // (5 + 10) * 1 = 15
        assert_eq!(g.calc_score(face_hand), 15);
    }

    #[test]
    fn test_card_sharp_triples_mult_on_repeat_hand_type_same_round() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap(); // HighCard

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let j = Jokers::CardSharp(CardSharp::default());
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // 1st play of HighCard this round: not yet played -> no bonus
        assert_eq!(g.calc_score(hand.clone()), 16);
        // 2nd play of HighCard, same round: already played -> X3 mult
        // (5 + 11) * (1 * 3) = 48
        assert_eq!(g.calc_score(hand.clone()), 48);

        g.clear_blind();

        // new round: the played-this-round set was cleared -> no bonus again
        assert_eq!(g.calc_score(hand), 16);
    }

    #[test]
    fn test_obelisk_scales_mult_for_hands_not_matching_most_played_type() {
        let ace = Card::new(Value::Ace, Suit::Heart);
        let high_card_hand = SelectHand::new(vec![ace]).best_hand().unwrap(); // HighCard

        let four_aces = Card::new(Value::Ace, Suit::Club);
        let four_of_kind_hand = SelectHand::new(vec![four_aces, four_aces, four_aces, four_aces])
            .best_hand()
            .unwrap(); // FourOfAKind

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };

        // Establish HighCard as the run's most-played type before Obelisk exists.
        for _ in 0..3 {
            g.calc_score(high_card_hand.clone());
        }

        g.money += 1000;
        g.stage = Stage::Shop();
        let j = Jokers::Obelisk(Obelisk::default());
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // FourOfAKind != most-played (HighCard, 3 plays) -> streak 0 -> 1
        // (60 + 44) * (7 + (7 * 0.2 * 1) as usize) = 104 * (7 + 1) = 832
        assert_eq!(g.calc_score(four_of_kind_hand.clone()), 832);
        // still != most-played (HighCard now leads 3 to 2) -> streak 1 -> 2
        // (60 + 44) * (7 + (7 * 0.2 * 2) as usize) = 104 * (7 + 2) = 936
        assert_eq!(g.calc_score(four_of_kind_hand), 936);
        // HighCard == most-played (now 4 plays, still highest) -> streak resets
        // (5 + 11) * 1 = 16
        assert_eq!(g.calc_score(high_card_hand), 16);
    }

    #[test]
    fn test_wee_joker_accumulates_chips_per_scored_two() {
        let two = Card::new(Value::Two, Suit::Heart);
        let two_hand = SelectHand::new(vec![two]).best_hand().unwrap(); // HighCard, one 2

        let ace = Card::new(Value::Ace, Suit::Heart);
        let ace_hand = SelectHand::new(vec![ace]).best_hand().unwrap(); // HighCard, no 2s

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut j = Jokers::WeeJoker(WeeJoker::default());
        j.set_instance_id(42);
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // scored 2: counter 0 -> 8; chips = level(5) + card(2) + counter(8) = 15
        assert_eq!(g.calc_score(two_hand.clone()), 15);
        // scored 2 again: counter 8 -> 16; chips = 5 + 2 + 16 = 23
        assert_eq!(g.calc_score(two_hand), 23);
        // no 2 this hand, but the accumulated bonus persists: chips = 5 + 11 + 16 = 32
        assert_eq!(g.calc_score(ace_hand), 32);
    }

    #[test]
    fn test_spare_trousers_accumulates_mult_per_two_pair_hand() {
        let ac = Card::new(Value::Ace, Suit::Club);
        let kc = Card::new(Value::King, Suit::Club);
        let two_pair_hand = SelectHand::new(vec![ac, ac, kc, kc]).best_hand().unwrap(); // TwoPair

        let ace = Card::new(Value::Ace, Suit::Heart);
        let ace_hand = SelectHand::new(vec![ace]).best_hand().unwrap(); // HighCard, no two pair

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut j = Jokers::SpareTrousers(SpareTrousers::default());
        j.set_instance_id(99);
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // two pair: counter 0 -> 2; mult = level(2) + counter(2) = 4
        // chips = level(20) + cards(2*11 + 2*10 = 42) = 62; score = 62 * 4 = 248
        assert_eq!(g.calc_score(two_pair_hand.clone()), 248);
        // two pair again: counter 2 -> 4; mult = 2 + 4 = 6; score = 62 * 6 = 372
        assert_eq!(g.calc_score(two_pair_hand), 372);
        // no two pair this hand, bonus persists: mult = level(1) + counter(4) = 5
        // chips = 5 + 11 = 16; score = 16 * 5 = 80
        assert_eq!(g.calc_score(ace_hand), 80);
    }

    #[test]
    fn test_trading_card_destroys_first_single_discard_only() {
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut j = Jokers::TradingCard(TradingCard::default());
        j.set_instance_id(1);
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        let c1 = Card::new(Value::Two, Suit::Heart);
        g.available.extend(vec![c1]);
        g.select_card(c1).unwrap();
        let money_before = g.money;
        g.discard_selected().unwrap();
        // first discard of the round, exactly 1 card: destroyed + $3
        assert_eq!(g.money, money_before + 3);
        assert!(!g.discarded.iter().any(|c| c.id == c1.id));

        let c2 = Card::new(Value::Three, Suit::Club);
        g.available.extend(vec![c2]);
        g.select_card(c2).unwrap();
        let money_before = g.money;
        g.discard_selected().unwrap();
        // second discard of the round, even though it's also 1 card: no-op
        assert_eq!(g.money, money_before);
        assert!(g.discarded.iter().any(|c| c.id == c2.id));
    }

    #[test]
    fn test_green_joker_mult_tracks_hands_played_minus_discards() {
        let ace_hand = SelectHand::new(vec![Card::new(Value::Ace, Suit::Heart)])
            .best_hand()
            .unwrap();

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut j = Jokers::GreenJoker(GreenJoker::default());
        j.set_instance_id(1);
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // chips = level(5) + card(11) = 16
        // no hands played, no discards: mult = level(1) + 0 = 1; score = 16
        assert_eq!(g.calc_score(ace_hand.clone()), 16);

        g.plays -= 1; // 1 hand played
                      // mult = 1 + (1 - 0) = 2; score = 16 * 2 = 32
        assert_eq!(g.calc_score(ace_hand.clone()), 32);

        g.discards_remaining -= 1; // 1 discard used
                                   // mult = 1 + (1 - 1) = 1; score = 16
        assert_eq!(g.calc_score(ace_hand.clone()), 16);

        g.discards_remaining -= 1; // 2 discards used
                                   // mult = 1 + (1 - 2) = 0 (floored, not negative); score = 0
        assert_eq!(g.calc_score(ace_hand), 0);
    }

    #[test]
    fn test_hit_the_road_mult_from_jacks_discarded_this_round() {
        let ace_hand = SelectHand::new(vec![Card::new(Value::Ace, Suit::Heart)])
            .best_hand()
            .unwrap();

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut j = Jokers::HitTheRoad(HitTheRoad::default());
        j.set_instance_id(1);
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        // play a hand containing a Jack first - it lands in `g.discarded`
        // (the deck-recycling pile) but must NOT count toward HitTheRoad's
        // bonus, which is scoped to `discarded_this_round` (Discard-action
        // cards only). If the joker's filter ever regressed to reading
        // `g.discarded` instead, this Jack would wrongly inflate the count
        // and the very next assertion would fail.
        let played_jack = Card::new(Value::Jack, Suit::Diamond);
        g.available.extend(vec![played_jack]);
        g.select_card(played_jack).unwrap();
        g.play_selected().unwrap();

        let jack1 = Card::new(Value::Jack, Suit::Club);
        g.available.extend(vec![jack1]);
        g.select_card(jack1).unwrap();
        g.discard_selected().unwrap();
        // 1 jack discarded (the played jack above doesn't count):
        // bonus = mult(1) * 0.5 * 1 = 0.5, truncates to 0
        assert_eq!(g.calc_score(ace_hand.clone()), 16);

        let jack2 = Card::new(Value::Jack, Suit::Spade);
        g.available.extend(vec![jack2]);
        g.select_card(jack2).unwrap();
        g.discard_selected().unwrap();
        // 2 jacks discarded across 2 separate discards this round: bonus = 1 * 0.5 * 2 = 1
        // mult = 1 + 1 = 2; score = 16 * 2 = 32
        assert_eq!(g.calc_score(ace_hand), 32);
    }

    #[test]
    fn test_yorick_mult_scales_with_run_total_cards_discarded() {
        let ace_hand = SelectHand::new(vec![Card::new(Value::Ace, Suit::Heart)])
            .best_hand()
            .unwrap();

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut j = Jokers::Yorick(Yorick::default());
        j.set_instance_id(1);
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        g.total_cards_discarded = 22;
        // 22 / 23 = 0 levels; score = 16
        assert_eq!(g.calc_score(ace_hand.clone()), 16);

        g.total_cards_discarded = 23;
        // 1 level: mult = 1 + (1 * 1) = 2; score = 16 * 2 = 32
        assert_eq!(g.calc_score(ace_hand.clone()), 32);

        g.total_cards_discarded = 46;
        // 2 levels: mult = 1 + (1 * 2) = 3; score = 16 * 3 = 48
        assert_eq!(g.calc_score(ace_hand), 48);
    }

    #[test]
    fn test_castle_chips_from_discarded_suit_this_round() {
        let ace_hand = SelectHand::new(vec![Card::new(Value::Ace, Suit::Club)])
            .best_hand()
            .unwrap();

        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut j = Jokers::Castle(Castle::default());
        j.set_instance_id(1);
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        g.joker_state_mut(1).unwrap().selector = Some(SelectorValue::Suit(Suit::Heart));

        // play a Heart first - it lands in `g.discarded` (deck-recycling
        // pile) but must NOT count toward Castle's bonus, which is scoped
        // to `discarded_this_round` (Discard-action cards only). If the
        // joker's filter ever regressed to reading `g.discarded` instead,
        // this Heart would wrongly inflate the count and the assertion
        // below would fail.
        let played_heart = Card::new(Value::Five, Suit::Heart);
        g.available.extend(vec![played_heart]);
        g.select_card(played_heart).unwrap();
        g.play_selected().unwrap();

        let h1 = Card::new(Value::Two, Suit::Heart);
        let h2 = Card::new(Value::Three, Suit::Heart);
        let c1 = Card::new(Value::Four, Suit::Club); // non-matching suit, doesn't count
        g.available.extend(vec![h1, h2, c1]);
        g.select_card(h1).unwrap();
        g.select_card(h2).unwrap();
        g.select_card(c1).unwrap();
        g.discard_selected().unwrap();

        // chips = level(5) + card(11) + 2 discarded hearts (not the played
        // one) * 3 = 22; mult = level(1); score = 22
        assert_eq!(g.calc_score(ace_hand), 22);
    }

    #[test]
    fn test_mail_in_rebate_pays_per_matching_rank_discarded() {
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut j = Jokers::MailInRebate(MailInRebate::default());
        j.set_instance_id(1);
        g.shop.jokers.push(j.clone());
        g.buy_joker(j).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        g.joker_state_mut(1).unwrap().selector = Some(SelectorValue::Value(Value::King));

        let k1 = Card::new(Value::King, Suit::Heart);
        let k2 = Card::new(Value::King, Suit::Spade);
        let three = Card::new(Value::Three, Suit::Club);
        g.available.extend(vec![k1, k2, three]);
        g.select_card(k1).unwrap();
        g.select_card(k2).unwrap();
        g.select_card(three).unwrap();
        let money_before = g.money;
        g.discard_selected().unwrap();
        // 2 kings discarded in this action: +$5 each
        assert_eq!(g.money, money_before + 10);

        let k3 = Card::new(Value::King, Suit::Diamond);
        g.available.extend(vec![k3]);
        g.select_card(k3).unwrap();
        let money_before = g.money;
        g.discard_selected().unwrap();
        // immediate per-event payout, not accumulated from prior discards
        assert_eq!(g.money, money_before + 5);
    }

    #[test]
    fn test_discard_selectors_reroll_on_clear_blind() {
        let mut g = Game {
            stage: Stage::Blind(Blind::Small),
            ..Default::default()
        };
        g.money += 1000;
        g.stage = Stage::Shop();
        let mut castle = Jokers::Castle(Castle::default());
        castle.set_instance_id(1);
        g.shop.jokers.push(castle.clone());
        g.buy_joker(castle).unwrap();
        let mut mail = Jokers::MailInRebate(MailInRebate::default());
        mail.set_instance_id(2);
        g.shop.jokers.push(mail.clone());
        g.buy_joker(mail).unwrap();
        g.stage = Stage::Blind(Blind::Small);

        assert_eq!(g.joker_state_mut(1).unwrap().selector, None);
        assert_eq!(g.joker_state_mut(2).unwrap().selector, None);

        g.clear_blind();

        assert!(g.joker_state_mut(1).unwrap().selector.is_some());
        assert!(g.joker_state_mut(2).unwrap().selector.is_some());
    }

    #[test]
    fn test_roll_discard_selector_sets_castle_and_mail_in_rebate() {
        // `roll_discard_selector` is called directly inside both real mint
        // chokepoints (`JokerGenerator::gen_joker`, `rng::seed_joker_with_id`)
        // - tested here directly rather than via `gen_joker`'s own random
        // rarity/pool selection. An earlier version of this test sampled
        // `gen_joker` in a loop hoping to draw both jokers within N tries,
        // which ties the test's pass/fail to incidental RNG-sequence
        // details - a future change to the joker roster or rarity weights
        // could shift whether a fixed seed lands on both within a bounded
        // number of draws, failing this test for no real regression.
        use rand::SeedableRng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(7);

        let mut castle = Jokers::Castle(Castle::default());
        roll_discard_selector(&mut rng, &mut castle);
        assert!(
            castle.state().selector.is_some(),
            "Castle minted with no selector"
        );

        let mut mail = Jokers::MailInRebate(MailInRebate::default());
        roll_discard_selector(&mut rng, &mut mail);
        assert!(
            mail.state().selector.is_some(),
            "MailInRebate minted with no selector"
        );
    }

    // --- Group A boss debuff x joker interactions ---
    // Each test plays/holds/discards a card that would normally trigger the
    // joker, but the card is debuffed by the relevant Group A boss (via
    // `non_debuffed`) - the joker's bonus must not apply.

    #[test]
    fn test_greedy_joker_does_not_count_debuffed_diamond() {
        let mut g = Game {
            current_boss: Some(BossBlind::Window),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::GreedyJoker(GreedyJoker::default())],
            ..Default::default()
        };
        let ace = Card::new(Value::Ace, Suit::Diamond);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        // (5) * 1 = 5 - debuffed card contributes nothing and isn't counted.
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_lusty_joker_does_not_count_debuffed_heart() {
        let mut g = Game {
            current_boss: Some(BossBlind::Head),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::LustyJoker(LustyJoker::default())],
            ..Default::default()
        };
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_wrathful_joker_does_not_count_debuffed_spade() {
        let mut g = Game {
            current_boss: Some(BossBlind::Goad),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::WrathfulJoker(WrathfulJoker::default())],
            ..Default::default()
        };
        let ace = Card::new(Value::Ace, Suit::Spade);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_gluttonous_joker_does_not_count_debuffed_club() {
        let mut g = Game {
            current_boss: Some(BossBlind::Club),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::GluttonousJoker(GluttonousJoker::default())],
            ..Default::default()
        };
        let ace = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_rough_gem_does_not_pay_for_debuffed_diamond() {
        let mut g = Game {
            current_boss: Some(BossBlind::Window),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::RoughGem(RoughGem::default())],
            ..Default::default()
        };
        let money_before = g.money;
        let ace = Card::new(Value::Ace, Suit::Diamond);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        g.calc_score(hand);
        assert_eq!(g.money, money_before);
    }

    #[test]
    fn test_bloodstone_does_not_trigger_on_debuffed_heart() {
        let mut g = Game {
            current_boss: Some(BossBlind::Head),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::Bloodstone(Bloodstone::default())],
            ..Default::default()
        };
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        // debuffed card is filtered before the probabilistic roll ever
        // happens, so this is deterministic despite Bloodstone's own RNG.
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_arrowhead_does_not_add_chips_for_debuffed_spade() {
        let mut g = Game {
            current_boss: Some(BossBlind::Goad),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::Arrowhead(Arrowhead::default())],
            ..Default::default()
        };
        let ace = Card::new(Value::Ace, Suit::Spade);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_onyx_agate_does_not_add_mult_for_debuffed_club() {
        let mut g = Game {
            current_boss: Some(BossBlind::Club),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::OnyxAgate(OnyxAgate::default())],
            ..Default::default()
        };
        let ace = Card::new(Value::Ace, Suit::Club);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_castle_does_not_count_debuffed_discarded_suit() {
        let mut j = Jokers::Castle(Castle::default());
        j.set_instance_id(1);
        let mut g = Game {
            current_boss: Some(BossBlind::Club),
            blind: Some(Blind::Boss),
            jokers: vec![j],
            ..Default::default()
        };
        g.joker_state_mut(1).unwrap().selector = Some(SelectorValue::Suit(Suit::Club));

        let club_card = Card::new(Value::Four, Suit::Club);
        g.available.extend(vec![club_card]);
        g.select_card(club_card).unwrap();
        g.discard_selected().unwrap();

        let ace_hand = SelectHand::new(vec![Card::new(Value::Ace, Suit::Heart)])
            .best_hand()
            .unwrap();
        // debuffed discarded Club doesn't count -> Castle contributes 0
        // chips. (5 + 11) * 1 = 16, not 16 + 3 = 19.
        assert_eq!(g.calc_score(ace_hand), 16);
    }

    #[test]
    fn test_hit_the_road_does_not_count_debuffed_discarded_jack() {
        let mut g = Game {
            current_boss: Some(BossBlind::Club),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::HitTheRoad(HitTheRoad::default())],
            ..Default::default()
        };
        let jack_club = Card::new(Value::Jack, Suit::Club);
        g.available.extend(vec![jack_club]);
        g.select_card(jack_club).unwrap();
        g.discard_selected().unwrap();

        let ace_hand = SelectHand::new(vec![Card::new(Value::Ace, Suit::Heart)])
            .best_hand()
            .unwrap();
        // debuffed discarded Jack doesn't count -> HitTheRoad contributes
        // 0 mult. (5 + 11) * 1 = 16, not (5 + 11) * 1.5 = 24.
        assert_eq!(g.calc_score(ace_hand), 16);
    }

    #[test]
    fn test_smiley_face_does_not_count_debuffed_face_card() {
        let mut g = Game {
            current_boss: Some(BossBlind::Plant),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::SmileyFace(SmileyFace::default())],
            ..Default::default()
        };
        let king = Card::new(Value::King, Suit::Heart);
        let hand = SelectHand::new(vec![king]).best_hand().unwrap();
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_scary_face_does_not_add_chips_for_debuffed_face_card() {
        let mut g = Game {
            current_boss: Some(BossBlind::Plant),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::ScaryFace(ScaryFace::default())],
            ..Default::default()
        };
        let king = Card::new(Value::King, Suit::Heart);
        let hand = SelectHand::new(vec![king]).best_hand().unwrap();
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_business_card_does_not_trigger_on_debuffed_face_card() {
        let mut g = Game {
            current_boss: Some(BossBlind::Plant),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::BusinessCard(BusinessCard::default())],
            ..Default::default()
        };
        let money_before = g.money;
        let king = Card::new(Value::King, Suit::Heart);
        let hand = SelectHand::new(vec![king]).best_hand().unwrap();
        g.calc_score(hand);
        assert_eq!(g.money, money_before);
    }

    #[test]
    fn test_photograph_does_not_double_mult_for_debuffed_face_card() {
        let mut g = Game {
            current_boss: Some(BossBlind::Plant),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::Photograph(Photograph::default())],
            ..Default::default()
        };
        let king = Card::new(Value::King, Suit::Heart);
        let hand = SelectHand::new(vec![king]).best_hand().unwrap();
        // mult stays at 1 (never doubled) -> 5 * 1 = 5, not 5 * 2 = 10.
        assert_eq!(g.calc_score(hand), 5);
    }

    #[test]
    fn test_ride_the_bus_ignores_debuffed_face_card() {
        let mut g = Game {
            current_boss: Some(BossBlind::Plant),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::RideTheBus(RideTheBus::default())],
            ..Default::default()
        };
        let king = Card::new(Value::King, Suit::Heart);
        let hand = SelectHand::new(vec![king]).best_hand().unwrap();
        // debuffed King doesn't count as a face card -> streak 0 -> 1,
        // +1 mult. chips = 5 (debuffed), mult = 1 + 1 = 2 -> 5 * 2 = 10.
        // If the debuff were ignored here, the King would reset the streak
        // instead (mult stays 1, score 5).
        assert_eq!(g.calc_score(hand), 10);
    }

    #[test]
    fn test_midas_mask_does_not_convert_debuffed_face_card() {
        let mut g = Game {
            current_boss: Some(BossBlind::Plant),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::MidasMask(MidasMask::default())],
            ..Default::default()
        };
        let king = Card::new(Value::King, Suit::Heart);
        g.available.extend(vec![king]);

        let hand = SelectHand::new(vec![king]);
        g.calc_score(hand.best_hand().unwrap());

        let scored = g.available.cards().into_iter().find(|c| c.id == king.id);
        assert_eq!(scored.unwrap().enhancement, None);
    }

    #[test]
    fn test_reserved_parking_does_not_trigger_on_debuffed_held_face_card() {
        let mut g = Game {
            current_boss: Some(BossBlind::Plant),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::ReservedParking(ReservedParking::default())],
            ..Default::default()
        };
        let money_before = g.money;
        let king = Card::new(Value::King, Suit::Heart);
        g.available.extend(vec![king]); // held, not played

        let ace = Card::new(Value::Ace, Suit::Diamond);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        g.calc_score(hand);
        assert_eq!(g.money, money_before);
    }

    #[test]
    fn test_baron_does_not_count_debuffed_held_king() {
        let mut g = Game {
            current_boss: Some(BossBlind::Plant),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::Baron(Baron::default())],
            ..Default::default()
        };
        let king = Card::new(Value::King, Suit::Heart);
        g.available.extend(vec![king]); // held, not played

        let ace = Card::new(Value::Ace, Suit::Diamond);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        // Baron never sees the held King (debuffed) -> mult stays 1.
        // (5 + 11) * 1 = 16, not * 1.5 = 24.
        assert_eq!(g.calc_score(hand), 16);
    }

    #[test]
    fn test_matador_pays_out_when_boss_ability_triggers() {
        // Club is Matador-Yes (docs/boss-blinds.md §2): a played Club card
        // gets debuffed, which sets boss_triggered_this_hand.
        let mut g = Game {
            current_boss: Some(BossBlind::Club),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::Matador(Matador::default())],
            ..Default::default()
        };
        let money_before = g.money;
        let king = Card::new(Value::King, Suit::Club);
        let hand = SelectHand::new(vec![king]).best_hand().unwrap();
        g.calc_score(hand);
        assert_eq!(g.money, money_before + 8);
    }

    #[test]
    fn test_matador_no_payout_without_boss_trigger() {
        let mut g = Game {
            current_boss: Some(BossBlind::Club),
            blind: Some(Blind::Boss),
            jokers: vec![Jokers::Matador(Matador::default())],
            ..Default::default()
        };
        let money_before = g.money;
        let ace = Card::new(Value::Ace, Suit::Heart);
        let hand = SelectHand::new(vec![ace]).best_hand().unwrap();
        g.calc_score(hand);
        assert_eq!(g.money, money_before);
    }
}

#[cfg(test)]
mod added_joker_tests {
    use super::*;
    use crate::action::Action;
    use crate::consumable::Consumable;
    use crate::planet::Planets;
    use crate::stage::{Blind, Stage};

    fn card(v: Value, s: Suit) -> Card {
        Card::new(v, s)
    }

    fn with_id(mut j: Jokers) -> Jokers {
        j.set_instance_id(mint_joker_id());
        j
    }

    #[test]
    fn order_jokers_puts_plus_mult_left_of_x_mult() {
        let mut g = Game::default();
        g.config.order_jokers = true;
        g.start();
        let mut poly = Jokers::TheJoker(TheJoker::default());
        poly.set_edition(Edition::Polychrome);
        let mut holo_duo = Jokers::TheDuo(TheDuo::default());
        holo_duo.set_edition(Edition::Holographic);
        for j in [
            Jokers::TheDuo(TheDuo::default()),
            Jokers::Banner(Banner::default()),
            poly,
            Jokers::TheJoker(TheJoker::default()),
            holo_duo,
            Jokers::Scholar(Scholar::default()),
        ] {
            g.jokers.push(with_id(j));
            g.jokers_changed();
        }
        let order: Vec<(&str, Edition)> = g.jokers.iter().map(|j| (j.name(), j.edition())).collect();
        assert_eq!(
            order,
            vec![
                ("Banner", Edition::Base),
                ("Joker", Edition::Base),
                ("Scholar", Edition::Base),
                ("Joker", Edition::Polychrome),
                ("The Duo", Edition::Holographic),
                ("The Duo", Edition::Base),
            ]
        );
    }

    #[test]
    fn order_jokers_off_by_default() {
        let g = game_pre(vec![Jokers::TheDuo(TheDuo::default()), Jokers::TheJoker(TheJoker::default())]);
        assert_eq!(g.jokers[0].name(), "The Duo");
    }

    /// Fresh game in the small blind holding these jokers.
    fn game_with(jokers: Vec<Jokers>) -> Game {
        let mut g = Game::default();
        g.start();
        g.handle_action(Action::SelectBlind(Blind::Small)).unwrap();
        for j in jokers {
            g.jokers.push(with_id(j));
        }
        g.jokers_changed();
        g
    }

    fn score(g: &mut Game, cards: Vec<Card>) -> usize {
        let hand = SelectHand::new(cards)
            .best_hand_with(g.hand_rules())
            .unwrap();
        g.calc_score(hand)
    }

    fn id_of(g: &Game, i: usize) -> usize {
        g.jokers[i].instance_id()
    }

    /// Clear the current blind by playing one card with the score topped up.
    fn clear_blind(g: &mut Game) {
        g.score = g.required_score();
        let c = g.available.cards()[0];
        g.handle_action(Action::SelectCard(c)).unwrap();
        g.handle_action(Action::Play()).unwrap();
        assert_eq!(g.stage, Stage::PostBlind());
    }

    fn row(g: &Game, name: &str) -> Option<usize> {
        g.tracking
            .round_end_rows
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| *d)
    }

    // ---- money

    #[test]
    fn golden_cloud9_rocket_pay_at_cash_out() {
        let mut g = game_with(vec![
            Jokers::GoldenJoker(GoldenJoker::default()),
            Jokers::Cloud9(Cloud9::default()),
            Jokers::Rocket(Rocket::default()),
        ]);
        clear_blind(&mut g);
        assert_eq!(row(&g, "GoldenJoker"), Some(4));
        assert_eq!(row(&g, "Cloud9"), Some(4)); // four 9s in a standard deck
        assert_eq!(row(&g, "Rocket"), Some(1));
        let before = g.money;
        let reward = g.reward;
        g.handle_action(Action::CashOut(0)).unwrap();
        assert_eq!(g.money, before + reward);
    }

    #[test]
    fn rocket_grows_after_boss() {
        let mut g = game_with(vec![Jokers::Rocket(Rocket::default())]);
        for blind in [Blind::Big, Blind::Boss] {
            clear_blind(&mut g);
            g.handle_action(Action::CashOut(0)).unwrap();
            g.handle_action(Action::NextRound()).unwrap();
            g.handle_action(Action::SelectBlind(blind)).unwrap();
        }
        clear_blind(&mut g);
        assert_eq!(row(&g, "Rocket"), Some(3)); // $1 + $2 for the boss
    }

    #[test]
    fn delayed_gratification_only_without_discards() {
        let mut g = game_with(vec![Jokers::DelayedGratification(
            DelayedGratification::default(),
        )]);
        clear_blind(&mut g);
        assert_eq!(row(&g, "DelayedGratification"), Some(8)); // $2 x 4 discards

        let mut g = game_with(vec![Jokers::DelayedGratification(
            DelayedGratification::default(),
        )]);
        let c = g.available.cards()[0];
        g.handle_action(Action::SelectCard(c)).unwrap();
        g.handle_action(Action::Discard()).unwrap();
        clear_blind(&mut g);
        assert_eq!(row(&g, "DelayedGratification"), None);
    }

    #[test]
    fn satellite_counts_distinct_planets() {
        let mut g = game_with(vec![Jokers::Satellite(Satellite::default())]);
        g.tracking.planets_used = vec![Planets::Mercury, Planets::Mercury, Planets::Venus];
        clear_blind(&mut g);
        assert_eq!(row(&g, "Satellite"), Some(2));
    }

    #[test]
    fn todo_list_pays_on_target_hand() {
        let mut g = game_with(vec![Jokers::ToDoList(ToDoList::default())]);
        assert!(
            g.jokers[0].state().selector.is_some(),
            "target rolled on add"
        );
        g.jokers[0].state_mut().selector = Some(SelectorValue::Hand(HandRank::OnePair));
        let money = g.money;
        score(
            &mut g,
            vec![card(Value::Ace, Suit::Heart), card(Value::Ace, Suit::Spade)],
        );
        assert_eq!(g.money, money + 4);
        score(&mut g, vec![card(Value::Ace, Suit::Heart)]);
        assert_eq!(g.money, money + 4);
    }

    #[test]
    fn egg_and_gift_card_raise_sell_value() {
        let mut g = game_with(vec![
            Jokers::Egg(Egg::default()),
            Jokers::GiftCard(GiftCard::default()),
        ]);
        let egg_base = g.jokers[0].sell_value();
        let gift_base = g.jokers[1].sell_value();
        clear_blind(&mut g);
        assert_eq!(g.joker_sell_value(&g.jokers[0].clone()), egg_base + 3 + 1);
        assert_eq!(g.joker_sell_value(&g.jokers[1].clone()), gift_base + 1);
    }

    // ---- conditional scoring (pair of aces: (10 + 22) * 2 = 64; ace high: 16)

    #[test]
    fn blackboard_needs_dark_held_cards() {
        let mut g = game_with(vec![Jokers::Blackboard(Blackboard::default())]);
        g.available.empty();
        g.available.extend(vec![
            card(Value::Two, Suit::Spade),
            card(Value::Three, Suit::Club),
        ]);
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 48);
        g.available.extend(vec![card(Value::Four, Suit::Heart)]);
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 16);
    }

    #[test]
    fn bootstraps_two_mult_per_five_dollars() {
        let mut g = game_with(vec![Jokers::Bootstraps(Bootstraps::default())]);
        g.money = 12;
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 16 * 5);
    }

    #[test]
    fn seeing_double_and_flower_pot() {
        let mut g = game_with(vec![Jokers::SeeingDouble(SeeingDouble::default())]);
        let pair = vec![card(Value::Ace, Suit::Club), card(Value::Ace, Suit::Heart)];
        assert_eq!(score(&mut g, pair), 128);
        let pair = vec![card(Value::Ace, Suit::Spade), card(Value::Ace, Suit::Heart)];
        assert_eq!(score(&mut g, pair), 64);

        let mut g = game_with(vec![Jokers::FlowerPot(FlowerPot::default())]);
        let quads: Vec<Card> = [Suit::Club, Suit::Spade, Suit::Heart, Suit::Diamond]
            .iter()
            .map(|s| card(Value::Ace, *s))
            .collect();
        assert_eq!(score(&mut g, quads), (60 + 44) * 7 * 3);
    }

    #[test]
    fn stuntman_chips_and_hand_size() {
        let g = game_with(vec![]);
        let size = g.hand_size();
        let mut g = game_with(vec![Jokers::Stuntman(Stuntman::default())]);
        assert_eq!(g.hand_size(), size - 2);
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 266);
    }

    #[test]
    fn swashbuckler_adds_other_sell_values() {
        let mut g = game_with(vec![
            Jokers::Swashbuckler(Swashbuckler::default()),
            Jokers::TheJoker(TheJoker::default()),
        ]);
        let sell = g.jokers[1].sell_value();
        assert_eq!(
            score(&mut g, vec![card(Value::Ace, Suit::Heart)]),
            16 * (1 + sell + 4)
        );
    }

    #[test]
    fn misprint_in_range() {
        let mut g = game_with(vec![Jokers::Misprint(Misprint::default())]);
        for _ in 0..50 {
            let s = score(&mut g, vec![card(Value::Ace, Suit::Heart)]);
            assert!((16..=16 * 24).contains(&s) && s % 16 == 0);
        }
    }

    #[test]
    fn ancient_idol_triboulet() {
        let mut g = game_with(vec![Jokers::AncientJoker(AncientJoker::default())]);
        g.jokers[0].state_mut().selector = Some(SelectorValue::Suit(Suit::Heart));
        g.jokers_changed();
        let pair = vec![card(Value::Ace, Suit::Club), card(Value::Ace, Suit::Heart)];
        assert_eq!(score(&mut g, pair), 32 * 3);

        let mut g = game_with(vec![Jokers::TheIdol(TheIdol::default())]);
        g.jokers[0].state_mut().selector = Some(SelectorValue::Card(Value::Ace, Suit::Heart));
        let pair = vec![card(Value::Ace, Suit::Club), card(Value::Ace, Suit::Heart)];
        assert_eq!(score(&mut g, pair), 128);

        let mut g = game_with(vec![Jokers::Triboulet(Triboulet::default())]);
        let kings = vec![
            card(Value::King, Suit::Club),
            card(Value::King, Suit::Heart),
        ];
        assert_eq!(score(&mut g, kings), (10 + 20) * 2 * 4);
    }

    #[test]
    fn idol_and_ancient_roll_each_round() {
        let mut g = game_with(vec![
            Jokers::AncientJoker(AncientJoker::default()),
            Jokers::TheIdol(TheIdol::default()),
        ]);
        let first = g.jokers[0].state().selector;
        assert!(matches!(first, Some(SelectorValue::Suit(_))));
        assert!(matches!(
            g.jokers[1].state().selector,
            Some(SelectorValue::Card(_, _))
        ));
        clear_blind(&mut g);
        assert_ne!(
            g.jokers[0].state().selector,
            first,
            "Ancient never repeats its suit"
        );
    }

    #[test]
    fn cavendish_gros_michel_throwback() {
        let ace = || vec![card(Value::Ace, Suit::Heart)];
        let mut g = game_with(vec![Jokers::Cavendish(Cavendish::default())]);
        assert_eq!(score(&mut g, ace()), 48);
        let mut g = game_with(vec![Jokers::GrosMichel(GrosMichel::default())]);
        assert_eq!(score(&mut g, ace()), 16 * 16);
        let mut g = game_with(vec![Jokers::Throwback(Throwback::default())]);
        g.tracking.blinds_skipped = 2;
        assert_eq!(score(&mut g, ace()), 16); // 1 mult x 1.5 truncates to 1
        g.tracking.blinds_skipped = 4;
        assert_eq!(score(&mut g, ace()), 32);
    }

    #[test]
    fn gros_michel_can_go_extinct() {
        let mut g = game_with(vec![Jokers::GrosMichel(GrosMichel::default())]);
        g.prob_mult = 100;
        clear_blind(&mut g);
        assert!(g.jokers.is_empty());
    }

    // ---- scaling

    #[test]
    fn ramen_loses_mult_per_discarded_card() {
        let mut g = game_with(vec![Jokers::Ramen(Ramen::default())]);
        let ace = || vec![card(Value::Ace, Suit::Heart), card(Value::Ace, Suit::Club)];
        assert_eq!(score(&mut g, ace()), 128);
        let cards: Vec<Card> = g.available.cards().into_iter().take(5).collect();
        for c in cards {
            g.handle_action(Action::SelectCard(c)).unwrap();
        }
        g.handle_action(Action::Discard()).unwrap();
        assert!((g.jokers[0].state().counter - 0.05).abs() < 1e-5);
        g.joker_state_mut(id_of(&g, 0)).unwrap().counter = 0.995;
        let c = g.available.cards()[0];
        g.handle_action(Action::SelectCard(c)).unwrap();
        g.handle_action(Action::Discard()).unwrap();
        assert!(g.jokers.is_empty(), "eaten at x1");
    }

    #[test]
    fn ice_cream_and_popcorn_melt() {
        let mut g = game_with(vec![Jokers::IceCream(IceCream::default())]);
        let ace = || vec![card(Value::Ace, Suit::Heart)];
        assert_eq!(score(&mut g, ace()), 116);
        assert_eq!(score(&mut g, ace()), 111);
        for _ in 0..17 {
            score(&mut g, ace());
        }
        assert_eq!(score(&mut g, ace()), 21); // last 5 chips, then gone
        assert!(g.jokers.is_empty());

        let mut g = game_with(vec![Jokers::Popcorn(Popcorn::default())]);
        assert_eq!(score(&mut g, ace()), 16 * 21);
        clear_blind(&mut g);
        assert_eq!(g.jokers[0].state().counter, 4.0);
    }

    #[test]
    fn runner_and_square_grow() {
        let straight = || {
            vec![
                card(Value::Two, Suit::Heart),
                card(Value::Three, Suit::Club),
                card(Value::Four, Suit::Heart),
                card(Value::Five, Suit::Spade),
                card(Value::Six, Suit::Heart),
            ]
        };
        let mut g = game_with(vec![Jokers::Runner(Runner::default())]);
        let base = (30 + 20) * 4;
        assert_eq!(score(&mut g, straight()), base + 15 * 4);
        assert_eq!(score(&mut g, straight()), base + 30 * 4);
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 16 + 30);

        let mut g = game_with(vec![Jokers::SquareJoker(SquareJoker::default())]);
        let four: Vec<Card> = straight().into_iter().take(4).collect();
        let before = score(&mut game_with(vec![]), four.clone());
        assert_eq!(score(&mut g, four), before + 4);
    }

    #[test]
    fn lucky_cat_counts_lucky_hits() {
        let mut g = game_with(vec![Jokers::LuckyCat(LuckyCat::default())]);
        g.prob_mult = 100;
        let mut lucky = card(Value::Ace, Suit::Heart);
        lucky.enhancement = Some(Enhancement::Lucky);
        // (5 + 11) * (1 + 20) * 1.25 = 420
        assert_eq!(score(&mut g, vec![lucky]), 16 * 26);
        assert_eq!(g.jokers[0].state().counter, 0.25);
    }

    #[test]
    fn constellation_and_hologram_scale() {
        let mut g = game_with(vec![Jokers::Constellation(Constellation::default())]);
        g.consumables.push(Consumable::Planet(Planets::Mercury));
        g.use_consumable(Consumable::Planet(Planets::Mercury))
            .unwrap();
        assert!((g.jokers[0].state().counter - 0.1).abs() < 1e-6);

        let mut g = game_with(vec![Jokers::Hologram(Hologram::default())]);
        g.on_cards_added(4);
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 32);
    }

    #[test]
    fn madness_and_dagger_on_blind_select() {
        let mut g = Game::default();
        g.start();
        for j in [
            Jokers::CeremonialDagger(CeremonialDagger::default()),
            Jokers::TheJoker(TheJoker::default()),
            Jokers::Madness(Madness::default()),
            Jokers::GreedyJoker(GreedyJoker::default()),
        ] {
            g.jokers.push(with_id(j));
        }
        g.jokers_changed();
        let joker_sell = g.jokers[1].sell_value();
        g.handle_action(Action::SelectBlind(Blind::Small)).unwrap();
        // Dagger ate The Joker, Madness ate one of the other two
        assert_eq!(g.jokers.len(), 2);
        assert!(!g.jokers.iter().any(|j| matches!(j, Jokers::TheJoker(_))));
        // Madness may have picked the Dagger itself
        if let Some(d) = g
            .jokers
            .iter()
            .find(|j| matches!(j, Jokers::CeremonialDagger(_)))
        {
            assert_eq!(d.state().counter as usize, 2 * joker_sell);
        }
        if let Some(m) = g.jokers.iter().find(|j| matches!(j, Jokers::Madness(_))) {
            assert_eq!(m.state().counter, 0.5);
        }
    }

    #[test]
    fn vampire_strips_enhancements() {
        let mut g = game_with(vec![Jokers::Vampire(Vampire::default())]);
        let mut c = g.available.cards()[0];
        g.available
            .mutate_card(c.id, |c| c.enhancement = Some(Enhancement::Bonus));
        c.enhancement = Some(Enhancement::Bonus);
        g.score = 0;
        g.handle_action(Action::SelectCard(c)).unwrap();
        g.handle_action(Action::Play()).unwrap();
        assert!((g.jokers[0].state().counter - 0.1).abs() < 1e-6);
        assert!(g
            .full_deck()
            .iter()
            .all(|d| d.id != c.id || d.enhancement.is_none()));
    }

    // ---- rules

    #[test]
    fn four_fingers_shortcut_smeared() {
        let hearts =
            |vals: &[Value]| -> Vec<Card> { vals.iter().map(|v| card(*v, Suit::Heart)).collect() };
        let g = game_with(vec![Jokers::FourFingers(FourFingers::default())]);
        let mut four = hearts(&[Value::Two, Value::Five, Value::Nine, Value::King]);
        four.push(card(Value::Ace, Suit::Club));
        let made = SelectHand::new(four)
            .best_hand_with(g.hand_rules())
            .unwrap();
        assert_eq!(made.rank, HandRank::Flush);
        assert_eq!(made.hand.len(), 4);

        let g = game_with(vec![Jokers::Shortcut(Shortcut::default())]);
        let mut gappy = hearts(&[Value::Two, Value::Four, Value::Six, Value::Eight]);
        gappy.push(card(Value::Ten, Suit::Club));
        let made = SelectHand::new(gappy)
            .best_hand_with(g.hand_rules())
            .unwrap();
        assert_eq!(made.rank, HandRank::Straight);

        let g = game_with(vec![Jokers::SmearedJoker(SmearedJoker::default())]);
        let mut red = hearts(&[Value::Two, Value::Five, Value::Nine]);
        red.extend([
            card(Value::King, Suit::Diamond),
            card(Value::Ace, Suit::Diamond),
        ]);
        let made = SelectHand::new(red).best_hand_with(g.hand_rules()).unwrap();
        assert_eq!(made.rank, HandRank::Flush);
    }

    #[test]
    fn smeared_applies_to_suit_jokers() {
        let diamond = || vec![card(Value::Ace, Suit::Diamond)];
        let mut g = game_with(vec![Jokers::LustyJoker(LustyJoker::default())]);
        assert_eq!(score(&mut g, diamond()), 16);
        let mut g = game_with(vec![
            Jokers::LustyJoker(LustyJoker::default()),
            Jokers::SmearedJoker(SmearedJoker::default()),
        ]);
        assert_eq!(score(&mut g, diamond()), 16 * 4);
    }

    #[test]
    fn without_rules_nothing_changes() {
        let mut four: Vec<Card> = [Value::Two, Value::Five, Value::Nine, Value::King]
            .iter()
            .map(|v| card(*v, Suit::Heart))
            .collect();
        four.push(card(Value::Ace, Suit::Club));
        assert_eq!(
            SelectHand::new(four).best_hand().unwrap().rank,
            HandRank::HighCard
        );
    }

    #[test]
    fn splash_scores_every_card() {
        let play = |jokers: Vec<Jokers>| {
            let mut g = game_with(jokers);
            g.score = 0;
            let cards = vec![
                card(Value::Ace, Suit::Heart),
                card(Value::King, Suit::Spade),
            ];
            g.available.empty();
            g.available.extend(cards.clone());
            for c in cards {
                g.handle_action(Action::SelectCard(c)).unwrap();
            }
            g.handle_action(Action::Play()).unwrap();
            g.score
        };
        assert_eq!(play(vec![]), 16); // ace high, the king is a kicker
        assert_eq!(play(vec![Jokers::Splash(Splash::default())]), 26);
    }

    #[test]
    fn oops_doubles_probabilities() {
        let mut g = game_with(vec![Jokers::OopsAllSixes(OopsAllSixes::default())]);
        assert!((0..100).all(|_| g.prob_roll(1, 2)));
    }

    #[test]
    fn seltzer_retriggers_for_eight_hands() {
        let mut g = game_with(vec![Jokers::Seltzer(Seltzer::default())]);
        let ace = || vec![card(Value::Ace, Suit::Heart)];
        for _ in 0..8 {
            assert_eq!(score(&mut g, ace()), 5 + 22);
        }
        assert!(g.jokers.is_empty());
        assert_eq!(score(&mut g, ace()), 16);
    }

    // ---- jokers added for the RL env (house rules where noted)

    /// Fresh game before the small blind is selected, holding these jokers.
    use crate::card::Seal;

    fn game_pre(jokers: Vec<Jokers>) -> Game {
        let mut g = Game::default();
        g.start();
        for j in jokers {
            g.jokers.push(with_id(j));
        }
        g.jokers_changed();
        g
    }

    /// PostBlind -> cash out -> shop -> next blind selected.
    fn next_blind(g: &mut Game) {
        while !g.stage.is_blind() {
            let a = g
                .gen_actions()
                .find(|a| {
                    matches!(
                        a,
                        Action::CashOut(_) | Action::NextRound() | Action::SelectBlind(_)
                    )
                })
                .expect("advance action");
            g.handle_action(a).unwrap();
        }
    }

    fn set_hand(g: &mut Game, cards: Vec<Card>) {
        g.available.empty();
        g.available.extend(cards);
    }

    fn play(g: &mut Game, cards: &[Card]) {
        for c in cards {
            g.handle_action(Action::SelectCard(*c)).unwrap();
        }
        g.handle_action(Action::Play()).unwrap();
    }

    fn discard(g: &mut Game, cards: &[Card]) {
        for c in cards {
            g.handle_action(Action::SelectCard(*c)).unwrap();
        }
        g.handle_action(Action::Discard()).unwrap();
    }

    #[test]
    fn hand_and_discard_limit_jokers() {
        let g = game_pre(vec![]);
        let (hs, hands, disc) = (g.hand_size(), g.plays_per_round(), g.discards_per_round());
        let g = game_pre(vec![Jokers::Juggler(Juggler::default())]);
        assert_eq!(g.hand_size(), hs + 1);
        let g = game_pre(vec![Jokers::Drunkard(Drunkard::default())]);
        assert_eq!(g.discards_per_round(), disc + 1);
        let g = game_pre(vec![Jokers::Troubadour(Troubadour::default())]);
        assert_eq!((g.hand_size(), g.plays_per_round()), (hs + 2, hands - 1));
        let g = game_pre(vec![Jokers::MerryAndy(MerryAndy::default())]);
        assert_eq!((g.hand_size(), g.discards_per_round()), (hs - 1, disc + 3));
        let g = game_pre(vec![
            Jokers::Burglar(Burglar::default()),
            Jokers::Drunkard(Drunkard::default()),
        ]);
        assert_eq!(
            (g.plays_per_round(), g.discards_per_round()),
            (hands + 3, 0)
        );
    }

    #[test]
    fn burglar_applies_when_blind_selected() {
        let mut g = game_pre(vec![Jokers::Burglar(Burglar::default())]);
        g.handle_action(Action::SelectBlind(Blind::Small)).unwrap();
        assert_eq!(g.plays, g.config.plays + 3);
        assert_eq!(g.discards(), 0);
    }

    #[test]
    fn turtle_bean_shrinks_each_round_then_leaves() {
        let mut g = game_pre(vec![Jokers::TurtleBean(TurtleBean::default())]);
        g.handle_action(Action::SelectBlind(Blind::Small)).unwrap();
        assert_eq!(g.hand_size(), 12);
        assert_eq!(g.available.cards().len(), 12);
        for size in [11, 10, 9] {
            clear_blind(&mut g);
            next_blind(&mut g);
            assert_eq!(g.hand_size(), size);
            assert_eq!(g.available.cards().len(), size);
        }
        clear_blind(&mut g);
        assert!(g.jokers.is_empty());
        assert_eq!(g.hand_size(), 8);
    }

    #[test]
    fn marble_adds_stone_card_on_blind_select() {
        let mut g = game_pre(vec![Jokers::MarbleJoker(MarbleJoker::default())]);
        g.handle_action(Action::SelectBlind(Blind::Small)).unwrap();
        let deck = g.full_deck();
        assert_eq!(deck.len(), 53);
        assert_eq!(
            deck.iter()
                .filter(|c| c.enhancement == Some(Enhancement::Stone))
                .count(),
            1
        );
    }

    #[test]
    fn certificate_adds_sealed_card_to_first_hand() {
        let mut g = game_pre(vec![Jokers::Certificate(Certificate::default())]);
        g.handle_action(Action::SelectBlind(Blind::Small)).unwrap();
        assert_eq!(g.available.cards().len(), 9);
        assert_eq!(g.full_deck().len(), 53);
        assert!(g.available.cards().iter().any(|c| c.seal.is_some()));
    }

    #[test]
    fn riff_raff_makes_two_common_jokers() {
        let mut g = game_pre(vec![Jokers::RiffRaff(RiffRaff::default())]);
        g.handle_action(Action::SelectBlind(Blind::Small)).unwrap();
        assert_eq!(g.jokers.len(), 3);
        assert!(g.jokers[1..].iter().all(|j| j.rarity() == Rarity::Common));
    }

    #[test]
    fn dna_copies_single_card_first_hand_only() {
        let mut g = game_with(vec![Jokers::Dna(Dna::default())]);
        let mut ace = card(Value::Ace, Suit::Spade);
        ace.seal = Some(Seal::Gold);
        let others: Vec<Card> = (0..7).map(|_| card(Value::Two, Suit::Club)).collect();
        let mut hand = vec![ace];
        hand.extend(others.clone());
        set_hand(&mut g, hand);
        let before = g.full_deck().len();
        play(&mut g, &[ace]);
        assert_eq!(g.full_deck().len(), before + 1);
        assert!(g
            .available
            .cards()
            .iter()
            .any(|c| c.value == Value::Ace && c.seal == Some(Seal::Gold) && c.id != ace.id));
        // second hand: no copy
        let before = g.full_deck().len();
        play(&mut g, &[others[0]]);
        assert_eq!(g.full_deck().len(), before);
    }

    #[test]
    fn space_joker_levels_played_hand() {
        let mut g = game_with(vec![
            Jokers::SpaceJoker(SpaceJoker::default()),
            Jokers::OopsAllSixes(OopsAllSixes::default()),
            Jokers::OopsAllSixes(OopsAllSixes::default()),
        ]);
        let a = card(Value::Ace, Suit::Spade);
        let b = card(Value::Ace, Suit::Heart);
        set_hand(&mut g, vec![a, b, card(Value::Two, Suit::Club)]);
        play(&mut g, &[a, b]);
        assert_eq!(g.planetarium.level(HandRank::OnePair).level, 2);
    }

    #[test]
    fn sixth_sense_destroys_lone_six_for_a_spectral() {
        let mut g = game_with(vec![Jokers::SixthSense(SixthSense::default())]);
        let six = card(Value::Six, Suit::Spade);
        set_hand(&mut g, vec![six, card(Value::Two, Suit::Club)]);
        let before = g.full_deck().len();
        play(&mut g, &[six]);
        assert_eq!(g.full_deck().len(), before - 1);
        assert!(matches!(
            g.consumables.as_slice(),
            [Consumable::Spectral(_)]
        ));
    }

    #[test]
    fn burnt_joker_levels_first_discarded_hand() {
        let mut g = game_with(vec![Jokers::BurntJoker(BurntJoker::default())]);
        let (a, b, c, d) = (
            card(Value::Nine, Suit::Spade),
            card(Value::Nine, Suit::Heart),
            card(Value::King, Suit::Spade),
            card(Value::King, Suit::Heart),
        );
        set_hand(&mut g, vec![a, b, c, d]);
        discard(&mut g, &[a, b]);
        assert_eq!(g.planetarium.level(HandRank::OnePair).level, 2);
        discard(&mut g, &[c, d]);
        assert_eq!(g.planetarium.level(HandRank::OnePair).level, 2);
    }

    #[test]
    fn hiker_gives_permanent_chips_per_trigger() {
        let mut g = game_with(vec![Jokers::Hiker(Hiker::default())]);
        let ace = card(Value::Ace, Suit::Spade);
        set_hand(&mut g, vec![ace, card(Value::Two, Suit::Club)]);
        play(&mut g, &[ace]);
        let after = g.full_deck().into_iter().find(|c| c.id == ace.id).unwrap();
        assert_eq!(after.bonus_chips, 5);
        assert_eq!(after.chips(), 16);
    }

    #[test]
    fn loyalty_card_x4_every_sixth_hand() {
        let mut g = game_with(vec![Jokers::LoyaltyCard(LoyaltyCard::default())]);
        let ace = || vec![card(Value::Ace, Suit::Heart)];
        for _ in 0..5 {
            assert_eq!(score(&mut g, ace()), 16);
        }
        assert_eq!(score(&mut g, ace()), 64);
        assert_eq!(score(&mut g, ace()), 16);
    }

    #[test]
    fn glass_joker_and_canio_grow_on_destroyed_cards() {
        let mut g = game_with(vec![
            Jokers::GlassJoker(GlassJoker::default()),
            Jokers::Canio(Canio::default()),
        ]);
        let mut glass = card(Value::Two, Suit::Club);
        glass.enhancement = Some(Enhancement::Glass);
        let king = card(Value::King, Suit::Club);
        set_hand(&mut g, vec![glass, king]);
        g.destroy_card(glass.id);
        g.destroy_card(king.id);
        assert_eq!(g.jokers[0].state().counter, 0.75);
        assert_eq!(g.jokers[1].state().counter, 1.0);
        // (5 + 11) * 1 -> x1.75 floors to 1 -> x2 = 32
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 32);
    }

    #[test]
    fn to_the_moon_doubles_interest() {
        let reward = |jokers: Vec<Jokers>| {
            let mut g = game_with(jokers);
            g.money = 20;
            clear_blind(&mut g);
            g.reward
        };
        let plain = reward(vec![]);
        let moon = reward(vec![Jokers::ToTheMoon(ToTheMoon::default())]);
        assert_eq!(moon, plain + 4);
    }

    // ---- shop / consumable jokers (idle in the RL env, which skips the shop)

    fn oops2() -> Vec<Jokers> {
        vec![
            Jokers::OopsAllSixes(OopsAllSixes::default()),
            Jokers::OopsAllSixes(OopsAllSixes::default()),
        ]
    }

    fn tarots(g: &Game) -> usize {
        g.consumables
            .iter()
            .filter(|c| matches!(c, Consumable::Tarot(_)))
            .count()
    }

    #[test]
    fn fortune_teller_counts_tarots_used() {
        let mut g = game_with(vec![Jokers::FortuneTeller(FortuneTeller::default())]);
        g.tracking.tarots_used = 3;
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 16 * 4);
    }

    #[test]
    fn tarot_use_is_counted() {
        use crate::tarot::{Tarot, TarotEffect};
        let mut g = game_with(vec![]);
        Tarot::Hermit.apply(&mut g).unwrap();
        assert_eq!(g.tracking.tarots_used, 1);
    }

    #[test]
    fn flash_card_grows_on_reroll() {
        let mut g = game_with(vec![Jokers::FlashCard(FlashCard::default())]);
        g.stage = Stage::Shop();
        g.money = 100;
        g.reroll().unwrap();
        g.reroll().unwrap();
        assert_eq!(g.jokers[0].state().counter, 4.0);
        g.stage = Stage::Blind(Blind::Small);
        assert_eq!(score(&mut g, vec![card(Value::Ace, Suit::Heart)]), 16 * 5);
    }

    #[test]
    fn red_card_grows_on_skipped_pack() {
        let mut g = game_with(vec![Jokers::RedCard(RedCard::default())]);
        g.stage = Stage::PackOpen();
        g.skip_pack().unwrap();
        assert_eq!(g.jokers[0].state().counter, 3.0);
    }

    #[test]
    fn hallucination_may_make_tarot_on_pack_open() {
        use crate::pack::{Pack, PackCategory, PackContent, PackSize};
        let mut jokers = oops2();
        jokers.push(Jokers::Hallucination(Hallucination::default()));
        let mut g = game_with(jokers);
        g.stage = Stage::Shop();
        g.money = 100;
        let pack = Pack {
            category: PackCategory::Celestial,
            size: PackSize::Normal,
            contents: vec![PackContent::Planet(Planets::Mercury)],
        };
        g.shop.packs.push(pack.clone());
        g.buy_pack(pack).unwrap();
        assert_eq!(tarots(&g), 1);
    }

    #[test]
    fn campfire_grows_on_sells_and_resets_after_boss() {
        let mut g = game_with(vec![Jokers::Campfire(Campfire::default())]);
        g.consumables.push(Consumable::Planet(Planets::Mercury));
        g.sell_consumable(0).unwrap();
        assert_eq!(g.jokers[0].state().counter, 0.25);
        g.blind = None;
        g.handle_round_end_for_test();
        assert_eq!(g.jokers[0].state().counter, 0.0);
    }

    #[test]
    fn cartomancer_makes_tarot_on_blind_select() {
        let mut g = game_pre(vec![Jokers::Cartomancer(Cartomancer::default())]);
        g.handle_action(Action::SelectBlind(Blind::Small)).unwrap();
        assert_eq!(tarots(&g), 1);
    }

    #[test]
    fn vagabond_makes_tarot_when_poor() {
        let mut g = game_with(vec![Jokers::Vagabond(Vagabond::default())]);
        g.money = 4;
        let a = card(Value::Ace, Suit::Heart);
        set_hand(&mut g, vec![a, card(Value::Two, Suit::Club)]);
        play(&mut g, &[a]);
        assert_eq!(tarots(&g), 1);
        g.money = 5;
        let b = g.available.cards()[0];
        play(&mut g, &[b]);
        assert_eq!(tarots(&g), 1);
    }

    #[test]
    fn superposition_and_seance() {
        let mut g = game_with(vec![
            Jokers::Superposition(Superposition::default()),
            Jokers::Seance(Seance::default()),
        ]);
        let hand: Vec<Card> = [
            Value::Ace,
            Value::Two,
            Value::Three,
            Value::Four,
            Value::Five,
        ]
        .iter()
        .map(|v| card(*v, Suit::Heart))
        .collect();
        set_hand(&mut g, hand.clone());
        play(&mut g, &hand);
        assert_eq!(tarots(&g), 1);
        assert!(g
            .consumables
            .iter()
            .any(|c| matches!(c, Consumable::Spectral(_))));
    }

    #[test]
    fn eight_ball_makes_tarot_per_scored_eight() {
        let mut jokers = oops2();
        jokers.push(Jokers::EightBall(EightBall::default()));
        let mut g = game_with(jokers);
        let e = card(Value::Eight, Suit::Heart);
        set_hand(&mut g, vec![e, card(Value::Two, Suit::Club)]);
        play(&mut g, &[e]);
        assert_eq!(tarots(&g), 1);
    }

    #[test]
    fn blind_ceiling_counts_final_hand_jokers() {
        let plain = game_with(vec![]).estimate_blind_ceiling(0, 1);
        let g = game_with(vec![]);
        assert!(plain >= g.required_score() / 4, "a fresh hand should score something");
        // Same seed and deck order: Acrobat's x3 on the last hand raises only that hand.
        let mut a = game_with(vec![]);
        a.jokers.push(with_id(Jokers::Acrobat(Acrobat::default())));
        a.jokers_changed();
        let mut b = a.clone();
        b.jokers.clear();
        b.jokers_changed();
        let (with, without) = (a.estimate_blind_ceiling(0, 1), b.estimate_blind_ceiling(0, 1));
        let per_hand = without / b.plays;
        assert_eq!(with, without + 2 * per_hand);
    }
}
