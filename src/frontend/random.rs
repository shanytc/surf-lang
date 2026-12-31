//! Python's `random` made calls of `random.sf`'s functions, and JavaScript's and Java's `Math.random()`. What a list, an
//! array or a text is given for becomes its method (`random.choice(xs)` is `xs.random_choice(g)`), `g` being where the
//! generator is: the program's one, `random.random()`, or that of `rng = random.Random(42)`.

use crate::frontend::names::Name;
use super::algorithms::{Imports, Tok, call, declares, is, values, word, words};
use super::token::Token;

/// The functions of the module that are the generator's alone: Surf's name for each, its parameters' names and what they are
/// where they aren't given.
const PLAIN: [(&str, &str, &[(&str, &str)]); 13] = [
    ("random", "__sf_random", &[]),
    ("uniform", "__sf_random_uniform", &[("a", ""), ("b", "")]),
    ("randint", "__sf_random_between", &[("a", ""), ("b", "")]),
    ("getrandbits", "__sf_random_bits", &[("k", "")]),
    ("gauss", "__sf_random_gauss", &[("mu", "0.0"), ("sigma", "1.0")]),
    ("normalvariate", "__sf_random_normal", &[("mu", "0.0"), ("sigma", "1.0")]),
    ("lognormvariate", "__sf_random_lognormal", &[("mu", "0.0"), ("sigma", "1.0")]),
    ("expovariate", "__sf_random_exponential", &[("lambd", "1.0")]),
    ("gammavariate", "__sf_random_gamma", &[("alpha", ""), ("beta", "")]),
    ("betavariate", "__sf_random_beta", &[("alpha", ""), ("beta", "")]),
    ("paretovariate", "__sf_random_pareto", &[("alpha", "")]),
    ("weibullvariate", "__sf_random_weibull", &[("alpha", ""), ("beta", "")]),
    ("vonmisesvariate", "__sf_random_mises", &[("mu", ""), ("kappa", "")]),
];

/// `given`, each at the place of the parameter it's for, by its place or its name (`k=3`), what isn't given as `parameters`
/// say. None if one's missing or there's one more.
fn placed(given: &[Vec<Tok>], parameters: &[(&str, &str)], at: &Tok) -> Option<Vec<Vec<Tok>>> {
    let mut out: Vec<Option<Vec<Tok>>> = vec![None; parameters.len()];
    for (n, value) in given.iter().enumerate() {
        let named = word(value, 0).filter(|_| is(value, 1, &Token::Assign));
        let place = match named {
            Some(name) => parameters.iter().position(|(p, _)| *p == name)?,
            None => n,
        };
        *out.get_mut(place)? = Some(value[if named.is_some() { 2 } else { 0 }..].to_vec());
    }
    out.into_iter().zip(parameters).map(|(value, (_, other))| value.or_else(|| (!other.is_empty()).then(|| words(other, at.1)))).collect()
}

/// What `range(...)`, all of `value`, goes from, up to and by.
fn range(value: &[Tok]) -> Option<Vec<Vec<Tok>>> {
    if word(value, 0) != Some("range") || !is(value, 1, &Token::LParen) {
        return None;
    }
    let (mut parts, close) = values(value, 1)?;
    if close + 1 != value.len() || parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let at = value[0].1;
    if parts.len() == 1 {
        parts.insert(0, words("0", at));
    }
    if parts.len() == 2 {
        parts.push(words("1", at));
    }
    Some(parts)
}

/// `function` of the module, given `given`, of the generator at `place`: what it is in Surf.
fn made(function: &str, given: &[Vec<Tok>], place: Vec<Tok>, from: &Tok, end: &Tok) -> Option<Vec<Tok>> {
    let (at, to) = (from.1, end.1);
    let with = |name: &str, rest: Vec<Vec<Tok>>| {
        let mut all = vec![place.clone()];
        all.extend(rest);
        Some(call(name, &all, at, to))
    };
    // (`(xs).name(...)`)
    let of = |xs: &[Tok], name: &str, rest: Vec<Vec<Tok>>| {
        let mut out = vec![(Token::LParen, at)];
        out.extend(xs.iter().cloned());
        out.extend([(Token::RParen, at), (Token::Dot, at)]);
        out.extend(call(name, &rest, at, to));
        out
    };
    if let Some((_, name, parameters)) = PLAIN.iter().find(|(python, ..)| *python == function) {
        return with(name, placed(given, parameters, from)?);
    }
    match function {
        "seed" if given.is_empty() || matches!(&given[..], [none] if word(none, 0) == Some("None")) => with("__sf_random_fresh", Vec::new()),
        "seed" => with("__sf_random_seed", placed(given, &[("a", "")], from)?),
        "randrange" => with(["__sf_random_to", "__sf_random_from", "__sf_random_step"].get(given.len().checked_sub(1)?)?, given.to_vec()),
        "triangular" => {
            let mut values = placed(given, &[("low", "0.0"), ("high", "1.0"), ("mode", "None")], from)?;
            if word(&values[2], 0) == Some("None") {
                // (halfway)
                let mut half = vec![(Token::LParen, at)];
                half.extend(values[0].iter().cloned());
                half.push((Token::Plus, at));
                half.extend(values[1].iter().cloned());
                half.extend([(Token::RParen, at), (Token::Star, at)]);
                half.extend(words("0.5", at));
                values[2] = half;
            }
            with("__sf_random_triangular", values)
        }
        "choice" => {
            let values = placed(given, &[("seq", "")], from)?;
            match range(&values[0]) {
                Some(parts) => with("__sf_random_choice_range", parts),
                None => Some(of(&values[0], "random_choice", vec![place])),
            }
        }
        "shuffle" => Some(of(&placed(given, &[("x", "")], from)?[0], "random_shuffle", vec![place])),
        "sample" => {
            let mut values = placed(given, &[("population", ""), ("k", "")], from)?;
            let k = values.pop()?;
            match range(&values[0]) {
                Some(mut parts) => {
                    parts.push(k);
                    with("__sf_random_sample_range", parts)
                }
                None => Some(of(&values[0], "random_sample", vec![place, k])),
            }
        }
        "choices" => {
            let values = placed(given, &[("population", ""), ("weights", "None"), ("cum_weights", "None"), ("k", "1")], from)?;
            let [xs, weights, sums, k] = <[Vec<Tok>; 4]>::try_from(values).ok()?;
            let none = |v: &[Tok]| word(v, 0) == Some("None");
            if none(&weights) && none(&sums) {
                return Some(of(&xs, "random_choices", vec![place, k]));
            }
            let sums = if none(&sums) { of(&weights, "random_sums", Vec::new()) } else { sums };
            Some(of(&xs, "random_choices_summed", vec![sums, place, k]))
        }
        _ => None,
    }
}

/// The names of the program's own generators: what `random.Random(...)` is given to, and what's said to be one (`rng: random.Random`).
fn generators(tokens: &[Tok], imports: &Imports) -> Vec<Name> {
    let mut out: Vec<Name> = Vec::new();
    for i in 0..tokens.len() {
        let Some(from) = class_at(tokens, i, imports).map(|_| i) else { continue };
        if from >= 2
            && matches!(tokens[from - 1].0, Token::Assign | Token::Colon)
            && let Some(name) = word(tokens, from - 2)
            && !out.iter().any(|o| o == name)
        {
            out.push(name.into());
        }
    }
    out
}

/// How many tokens name Python's class at `i`: `random.Random`, or `Random` of `from random import Random`.
fn class_at(tokens: &[Tok], i: usize, imports: &Imports) -> Option<usize> {
    let name = word(tokens, i)?;
    if i > 0 && matches!(tokens[i - 1].0, Token::Dot | Token::ColonColon) {
        return None;
    }
    if is(tokens, i + 1, &Token::Dot) && word(tokens, i + 2) == Some("Random") && imports.modules.iter().any(|(alias, module)| alias == name && module == "random") {
        return Some(3);
    }
    imports.names.iter().any(|(alias, module, of)| alias == name && module == "random" && of == "Random").then_some(1)
}

/// Those calls in `tokens` made Surf's. Whether there are any.
pub fn random(tokens: &mut Vec<Tok>, imports: &Imports) -> bool {
    let python = imports.modules.iter().any(|(_, module)| module == "random") || imports.names.iter().any(|(_, module, _)| module == "random");
    let own = tokens.windows(2).any(|w| declares(&w[0].0) && word(w, 1) == Some("random"));
    let theirs = if python { generators(tokens, imports) } else { Vec::new() };
    let mut any = false;
    // (from the end: what's in a call's brackets first)
    let mut i = tokens.len();
    while i > 0 {
        i -= 1;
        // JavaScript's and Java's `Math.random()`
        if word(tokens, i) == Some("Math") && is(tokens, i + 1, &Token::Dot) && word(tokens, i + 2) == Some("random") && is(tokens, i + 3, &Token::LParen) && is(tokens, i + 4, &Token::RParen) {
            let quick = call("__sf_quick_random", &[], tokens[i].1, tokens[i + 4].1);
            tokens.splice(i..i + 5, quick);
            any = true;
            continue;
        }
        if !python {
            continue;
        }
        // `random.Random(42)`, and `rng: random.Random`
        if let Some(size) = class_at(tokens, i, imports) {
            let at = tokens[i].1;
            let class = (Token::Identifier(("__sf_Random").into()), at);
            match values(tokens, i + size).filter(|_| is(tokens, i + size, &Token::LParen)) {
                Some((given, close)) => {
                    let mut new = vec![class, (Token::ColonColon, at)];
                    new.extend(call(if given.is_empty() { "new" } else { "from" }, &given, at, tokens[close].1));
                    tokens.splice(i..=close, new);
                }
                None => {
                    tokens.splice(i..i + size, [class]);
                }
            }
            any = true;
            continue;
        }
        // `rng.randint(1, 6)`, `self.rng.random()`
        if let Some(name) = word(tokens, i)
            && theirs.iter().any(|t| t == name)
            && is(tokens, i + 1, &Token::Dot)
            && is(tokens, i + 3, &Token::LParen)
            && let Some(function) = word(tokens, i + 2)
        {
            let mut start = i;
            while start >= 2 && is(tokens, start - 1, &Token::Dot) && word(tokens, start - 2).is_some() {
                start -= 2;
            }
            let Some((given, close)) = values(tokens, i + 3) else { continue };
            let mut place = tokens[start..=i].to_vec();
            place.push((Token::Dot, tokens[i].1));
            place.extend(call("place", &[], tokens[i].1, tokens[i].1));
            if let Some(new) = made(function, &given, place, &tokens[start], &tokens[close]) {
                tokens.splice(start..=close, new);
                i = start;
            }
            continue;
        }
        if own && word(tokens, i) == Some("random") && is(tokens, i + 1, &Token::LParen) {
            continue;
        }
        if let Some(("random", function, open)) = imports.called(tokens, i) {
            let Some((given, close)) = values(tokens, open) else { continue };
            let at = tokens[i].1;
            let place = vec![(Token::Ampersand, at), (Token::Identifier(("__sf_twister").into()), at)];
            if let Some(new) = made(function, &given, place, &tokens[i], &tokens[close]) {
                tokens.splice(i..=close, new);
                any = true;
            }
        }
    }
    any
}
