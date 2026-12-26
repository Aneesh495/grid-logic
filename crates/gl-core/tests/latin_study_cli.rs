use std::path::PathBuf;
use std::process::Command;

#[test]
fn latin_study_actual_offline_entrypoint() {
    let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir=std::env::temp_dir().join(format!("grid-logic-latin-cli-{}",std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let archive=dir.join("a.tar");
    let second=dir.join("b.tar");
    let isolated=dir.join("isolated");
    std::fs::create_dir_all(&isolated).unwrap();
    let python=if cfg!(windows) {"python"} else {"python3"};
    for target in [&archive,&second] {
        let packed=Command::new(python).arg(root.join("scripts/package-latin-study.py")).arg(target).output().unwrap();
        assert!(packed.status.success(),"{}",String::from_utf8_lossy(&packed.stderr));
        print!("{}",String::from_utf8_lossy(&packed.stdout));
    }
    assert_eq!(std::fs::read(&archive).unwrap(),std::fs::read(&second).unwrap());
    let extraction=Command::new(python).args(["-c",
        "import hashlib,sys,tarfile,pathlib; root=pathlib.Path(sys.argv[2]); t=tarfile.open(sys.argv[1]); t.extractall(root,filter='data'); assert all(hashlib.sha256((root / n).read_bytes()).hexdigest()==h for h,n in (line.split('  ',1) for line in (root/'MANIFEST.sha256').read_text().splitlines()))"])
        .arg(&archive).arg(&isolated).output().unwrap();
    assert!(extraction.status.success(),"{}",String::from_utf8_lossy(&extraction.stderr));
    let repack=dir.join("c.tar");
    let packed=Command::new(python).arg(isolated.join("scripts/package-latin-study.py")).arg(&repack).output().unwrap();
    assert!(packed.status.success());
    assert_eq!(std::fs::read(&archive).unwrap(),std::fs::read(&repack).unwrap());
    let native=dir.join(if cfg!(windows) {"native-tests.exe"} else {"native-tests"});
    let native_build=Command::new("rustc").args(["--edition=2021","--test","-O"])
        .arg(isolated.join("crates/gl-core/src/latin_trade_study.rs")).arg("-o").arg(&native).output().unwrap();
    assert!(native_build.status.success(),"{}",String::from_utf8_lossy(&native_build.stderr));
    let native_result=Command::new(&native).current_dir(&dir).output().unwrap();
    print!("{}",String::from_utf8_lossy(&native_result.stdout));
    assert!(native_result.status.success(),"{}",String::from_utf8_lossy(&native_result.stderr));
    let exe=dir.join(if cfg!(windows) {"latin-study.exe"} else {"latin-study"});
    let compile=Command::new("rustc").args(["--edition=2021","-O"])
        .arg(isolated.join("study/latin/main.rs")).arg("-o").arg(&exe).output().unwrap();
    assert!(compile.status.success(),"{}",String::from_utf8_lossy(&compile.stderr));
    let grid="0123123023013012";
    let inspect=Command::new(&exe).current_dir(&dir).args(["inspect","4",grid]).output().unwrap();
    assert!(inspect.status.success());
    assert_eq!(String::from_utf8(inspect.stdout).unwrap(),"order=4\nraw_moves=16\ndistinct_neighbors=12\n");
    let result=Command::new(&exe).current_dir(&dir).args(["component","4",grid,"576"]).output().unwrap();
    assert!(result.status.success(),"{}",String::from_utf8_lossy(&result.stderr));
    let file=dir.join("proof.txt");
    assert_eq!(result.stdout.len(),18570);
    std::fs::write(&file,&result.stdout).unwrap();
    // Golden bytes derived independently from literal subset graph BFS,
    // not the Rust component producer or its replay verifier.
    let golden=Command::new(python).args(["-c",
        "import hashlib,sys,pathlib; assert hashlib.sha256(pathlib.Path(sys.argv[1]).read_bytes()).hexdigest()=='32e85ca0dc4469673331b4435d6202e4ff8e82bdc2422ec51222c0dc5b514da6'"])
        .arg(&file).output().unwrap();
    assert!(golden.status.success(),"{}",String::from_utf8_lossy(&golden.stderr));
    let verify=Command::new(&exe).current_dir(&dir).args(["verify","4",grid]).arg(&file).output().unwrap();
    assert!(verify.status.success());
    assert_eq!(String::from_utf8(verify.stdout).unwrap(),"verified vertices=576 edges=3456\n");
    let unresolved=Command::new(&exe).current_dir(&dir).args(["component","4",grid,"575"]).output().unwrap();
    assert_eq!(unresolved.status.code(),Some(3));
    assert!(unresolved.stdout.is_empty());
    let changed=String::from_utf8(result.stdout).unwrap().replace("4, 576, 3456","4, 576, 3457");
    std::fs::write(&file,changed).unwrap();
    let bad=Command::new(&exe).current_dir(&dir).args(["verify","4",grid]).arg(&file).output().unwrap();
    assert_eq!(bad.status.code(),Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}
