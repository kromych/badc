//! What `std` does on WASI Preview 1, and what it says about the rest.
use std::collections::HashMap;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs, process, thread};

fn files(dir: &Path) -> io::Result<()> {
    let path = dir.join("new.txt");
    let mut file = fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path)?;
    file.write_all(b"first line\nsecond line\n")?;
    file.seek(SeekFrom::Start(6))?;
    let mut word = [0; 4];
    file.read_exact(&mut word)?;
    assert_eq!(&word, b"line");
    file.set_len(11)?;
    assert_eq!(file.metadata()?.len(), 11);
    drop(file);
    fs::OpenOptions::new().append(true).open(&path)?.write_all(b"last")?;
    assert_eq!(fs::read_to_string(&path)?, "first line\nlast");
    let again = fs::File::create_new(&path).unwrap_err();
    assert_eq!(again.kind(), ErrorKind::AlreadyExists);

    let sub = dir.join("a/b");
    fs::create_dir_all(&sub)?;
    fs::rename(&path, sub.join("moved.txt"))?;
    assert!(!path.exists() && sub.join("moved.txt").is_file() && sub.is_dir());
    assert_eq!(fs::copy(sub.join("moved.txt"), sub.join("copy.txt"))?, 15);
    let changed = fs::metadata(sub.join("copy.txt"))?.modified()?;
    assert!(changed.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() > 1 << 30);
    assert_eq!(fs::read(dir.join("none")).unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(fs::remove_dir(&sub).unwrap_err().kind(), ErrorKind::DirectoryNotEmpty);

    env::set_current_dir(dir.join("a"))?;
    assert_eq!(env::current_dir()?, dir.join("a"));
    assert_eq!(fs::read("b/moved.txt")?.len(), 15);
    fs::remove_file("b/copy.txt")?;
    // Only what the host opens for the program can be a directory of it.
    assert_eq!(env::set_current_dir("/other").unwrap_err().kind(), ErrorKind::NotFound);
    env::set_current_dir("..")?;
    assert!(env::current_dir()? == dir && Path::new("a/b/moved.txt").exists());
    Ok(())
}

fn names(dir: &Path) -> io::Result<Vec<String>> {
    let entries = fs::read_dir(dir)?.map(|e| e.map(|e| e.file_name().into_string().unwrap()));
    let mut names = entries.collect::<io::Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    println!("{:?} {:?}", &args[1..], env::var("GREETING"));
    println!("{} {} {}", env::consts::ARCH, env::consts::FAMILY, usize::BITS);

    let mut text = String::new();
    println!("{:?} {text:?}", io::stdin().read_to_string(&mut text).map_err(|e| e.kind()));

    let dir = Path::new("/data");
    files(dir).expect("files");
    match args[1].as_str() {
        "list" => println!("{:?}", names(&dir.join("a/b")).expect("names")),
        _ => println!("not listed"),
    }

    let start = Instant::now();
    thread::sleep(Duration::from_millis(20));
    let slept = start.elapsed();
    println!("{}", slept >= Duration::from_millis(20) && slept < Duration::from_secs(20));
    thread::yield_now();
    // The keys of the tables are random numbers of the system.
    let map: HashMap<_, _> = (0..100).map(|n| (n, n * n)).collect();
    println!("{} {}", map[&9], map.len());

    let unsupported = |kind: ErrorKind| kind == ErrorKind::Unsupported;
    let spawned = thread::Builder::new().spawn(|| ()).map(drop);
    println!("{}", spawned.is_err_and(|e| unsupported(e.kind())));
    println!("{}", process::Command::new("x").status().is_err_and(|e| unsupported(e.kind())));
    println!("{}", fs::canonicalize("/").is_err_and(|e| unsupported(e.kind())));
    let lock = std::sync::Mutex::new(1);
    *lock.lock().unwrap() += 1;
    println!("{}", lock.into_inner().unwrap());

    eprintln!("ends");
    if args.len() > 2 {
        let none: Option<u8> = None;
        none.expect(&args[2]);
    }
    process::exit(7);
}
