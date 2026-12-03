use crate::config::*;
use std::{collections::{HashMap, HashSet}, io::ErrorKind::{InvalidFilename, InvalidInput}, iter::Peekable, path::Path, str::Chars, vec};
use walkdir::WalkDir;

#[derive(Debug)]
pub struct Marking {
    pub domain: Option<String>,
    pub file: String,
    pub category: String,
    pub text: String
}

struct CommentFormat {ntl_start: Option<String>, block_start: Option<String>, block_end: Option<String>}

struct CommentParserState<'a> {
    peeker: Peekable<Chars<'a>>,
    
    // comment detection
    in_comment: bool,
    is_nlt: bool,
    pat_len: u8,
    possibilities: (bool, bool, bool),

    // enclosures
    parentheses: i16,
    square_brackets: i16,
    curly_braces: i16,
    quoted: (bool, bool),
    escaped: bool
}

struct MarkingParser {
    category_stub: String,
    text_stub: String,
    in_marking: bool
}

fn process_comment_char(c: &char, parser: &mut MarkingParser, paren_state: (&mut i16, &mut i16, &mut i16), markings: &mut Vec<Marking>, category_data: (&HashSet<char>, &HashSet<&str>), place: (&str, &Option<String>)) {
    match parser.in_marking {
        false => {
            if category_data.0.contains(c) {
                parser.category_stub.push(*c);
            } else {
                if parser.category_stub.len() != 0 {
                    parser.category_stub.clear();
                }
            }
            
            //ASSUMPTION: no category starts or ends with a space
            if category_data.1.contains(parser.category_stub.trim()) {
                parser.in_marking = true; 
            }
        },
        true => {
            if parser.text_stub.len() == 0 {
                if *c == ':' {
                    parser.text_stub.push(*c);
                    *paren_state.0 = 0;
                    *paren_state.1 = 0;
                    *paren_state.2 = 0;
                } else {
                    markings.push(Marking {
                        domain: place.1.clone(), file: place.0.to_string(),
                        //ASSUMPTION: no category starts or ends with a space
                        category: parser.category_stub.trim().to_string(),
                        text: parser.text_stub.trim().to_string()
                    });
                    parser.in_marking = false;
                    parser.category_stub.clear();
                }
            } else {
                parser.text_stub.push(*c);
                if *paren_state.0 < 0 || *paren_state.1 < 0 || *paren_state.2 < 0 {
                    markings.push(Marking {
                        domain: place.1.clone(), file: place.0.to_string(),
                        //ASSUMPTION: no category starts or ends with a space
                        category: parser.category_stub.trim().to_string(),
                        text: parser.text_stub.strip_prefix(":").or(Some("")).unwrap().trim().to_string()
                    });
                    parser.in_marking = false;
                    parser.category_stub.clear();
                    parser.text_stub.clear();
                }
            }
        }
    }
}

fn scan_file(_config: &Config, file: &Path, domain: Option<String>, c_format: &CommentFormat, cat_charset: &HashSet<char>, categories: &HashSet<&str>) -> std::io::Result<Vec<Marking>> {
    let mut toret = vec![];

    let filename = match file.to_str() {
        Some(v) => v,
        None => {
            return Err(std::io::Error::new(InvalidFilename, "Could not convert filename into a string."))
        }
    };

    let contents = std::fs::read_to_string(file)?;
    
    let mut state = CommentParserState {
        peeker: contents.chars().peekable(),
        
        // comment_parsing
        in_comment: false,
        is_nlt: false,
        pat_len: 0,
        possibilities: (false, false, false),
        
        // enclosures
        parentheses: 0,
        curly_braces: 0,
        square_brackets: 0,
        quoted: (false, false),
        escaped: false,
    };

    let mut parser = MarkingParser {
        category_stub: String::new(),
        text_stub: String::new(),
        in_marking: false
    };

    while let Some(c) = state.peeker.peek() {
        state.possibilities = (
            c_format.ntl_start  .as_ref().map(|s| s.chars().nth(state.pat_len.into())) == Some(Some(*c)),
            c_format.block_start.as_ref().map(|s| s.chars().nth(state.pat_len.into())) == Some(Some(*c)),
            c_format.block_end  .as_ref().map(|s| s.chars().nth(state.pat_len.into())) == Some(Some(*c))
        );

        if state.possibilities == (false, false, false) {
            state.pat_len = 0;
        } else {
            state.pat_len += 1;
        }

        match (state.escaped, c) {
            // brackets and stuff
            (_, '(') => {
                state.parentheses += 1;
            },
            (_, ')') => {
                state.parentheses -= 1;
            },
            (_, '{') => {
                state.curly_braces += 1;
            },
            (_, '}') => {
                state.curly_braces -= 1;
            },
            (_, '[') => {
                state.square_brackets += 1;
            },
            (_, ']') => {
                state.square_brackets -= 1;
            },

            // quoting
            (false, '"') => {
                // stops mixing " and ' from working
                state.quoted.0 = !state.quoted.0 && !state.quoted.1;
            },
            (false, '\'') => {
                // stops mixing " and ' from working
                state.quoted.1 = !state.quoted.0 && !state.quoted.1;
            },
            _ => ()
        }

        // ASSUMPTION: c_format.ntl_start != c_format.block_start
        // ASSUMPTION: the comment pattern either doesn't contain parentheses or it's balanced
        match (c, state.quoted, state.in_comment, state.is_nlt, state.pat_len, state.possibilities.0, state.possibilities.1, state.possibilities.2) {
            (_, (false, false), false, false, l, true, _, _) 
                if c_format.ntl_start.as_ref().map(|s| s.len()) == Some(l as usize)  => {
                    state.in_comment = true;
                    state.is_nlt = true;
                    state.pat_len = 0;
            },
            (_, _, false, false, l, _, true, _) 
                if c_format.block_start.as_ref().map(|s| s.len()) == Some(l as usize)  => {
                    state.in_comment = true;
                    state.is_nlt = false;
                    state.pat_len = 0;

            },
            (_, _, true, false, l, _, _, true) 
                if c_format.block_end.as_ref().map(|s| s.len()) == Some(l as usize)  => {
                    state.in_comment = false;
                    state.is_nlt = false;
                    state.pat_len = 0;

                    if parser.in_marking {
                        if parser.text_stub.len() != 0 && parser.text_stub.chars().nth(0) == Some(':') {
                            toret.push(Marking {
                                domain: domain.clone(), file: filename.to_string(),
                                //ASSUMPTION: no category starts or ends with a space
                                category: parser.category_stub.trim().to_string(),
                                text: parser.text_stub.strip_prefix(":").or(Some("")).unwrap().trim().to_string()
                            });
                        } else {
                            toret.push(Marking {
                                domain: domain.clone(), file: filename.to_string(),
                                //ASSUMPTION: no category starts or ends with a space
                                category: parser.category_stub.trim().to_string(),
                                text: parser.text_stub.trim().to_string()
                            });
                        }
                        parser.in_marking = false;
                        parser.category_stub.clear();
                        parser.text_stub.clear();
                    }
            },
            ('\n', _, true, true, _, _, _, _) => {
                state.in_comment = false;
                state.is_nlt = false;
                state.pat_len = 0;
                    
                if parser.in_marking {
                    if parser.text_stub.len() != 0 && parser.text_stub.chars().nth(0) == Some(':') {
                        toret.push(Marking {
                            domain: domain.clone(), file: filename.to_string(),
                            category: parser.category_stub.trim().to_string(),
                            text: parser.text_stub.strip_prefix(":").or(Some("")).unwrap().trim().to_string()
                        });
                    } else {
                        toret.push(Marking {
                            domain: domain.clone(), file: filename.to_string(),
                            category: parser.category_stub.trim().to_string(),
                            text: parser.text_stub.trim().to_string()
                        });
                    }
                    parser.in_marking = false;
                    parser.category_stub.clear();
                    parser.text_stub.clear();
                }

            },
            (c, _, true, _, _, _, _, _) => process_comment_char(c, &mut parser, (&mut state.parentheses, &mut state.curly_braces, &mut state.square_brackets), &mut toret, (cat_charset, categories), (filename, &domain)),
            _ => ()
        }

        // escaping(needs precise order of operations so separate)
        state.escaped = false;
        if *c == '\\' {
            state.escaped = true;
        }


        state.peeker.next();
    }

    //TODO: edge case handling for unclosed comment

    Ok(toret)
}

pub fn discover_markings(config: Config) -> std::io::Result<Vec<Marking>> {
    let dir2walk = config.base_dir.clone().unwrap_or(".".to_string());

    let mut categorey_charset = HashSet::<char>::new();
    let mut categories = HashSet::<&str>::new();

    for cat in &config.categories {
        for c in cat.chars() {
            categorey_charset.insert(c);
        }
        categories.insert(&cat);
    }

    let mut comment_formats = HashMap::<String, CommentFormat>::new();

    for f in &config.comment_formats {
        if f.ext.is_empty() {
            continue
        }

        let ext = if f.ext.starts_with('.') {
            f.ext[1..].to_string()
        } else {
            f.ext.clone()
        };

        comment_formats.insert(ext, 
            CommentFormat {ntl_start: f.nlt_start.clone(), block_start: f.block_start.clone(), block_end: f.block_end.clone()});
    }
    
    let walker = WalkDir::new(&dir2walk);

    let mut toret = vec![];

    for e in walker.into_iter().flatten() {
        if !e.file_type().is_file() {
            continue;
        }

        if let Some(x) = e.path().extension()
            && let Some(s) = x.to_str()
                && comment_formats.contains_key(s) {
                    let stripped_path = match e.path().strip_prefix(&dir2walk) {
                        Ok(v) => v,
                        Err(e) => return Err(std::io::Error::new(InvalidInput, format!("Could not strip path: {e}")))
                    };

                    let domain = config.domains.as_ref().and_then(|d| {
                        d.iter().find_map(|f| {
                            let (k, v) = f.iter().next()?;
                            let prefix = v.as_str();
                            stripped_path.starts_with(prefix).then(|| k.to_string())
                        })
                    });
                   
                    let file_markings = scan_file(&config, stripped_path, domain, &comment_formats[s], &categorey_charset, &categories)?;
                    toret.extend(file_markings);
                }
    }

    Ok(toret)
}

