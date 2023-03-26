pub fn load_string(file_name: &str, dir: &str) -> String {
    let path = std::path::Path::new(dir)
        .join("assets")
        .join(file_name);
    let txt = std::fs::read_to_string(path);

    match txt {
        Ok(txt) => {
            txt
        }
        Err(e) => {
            panic!("Failed load_string {} {}", file_name, e);
        }
    }
}

pub fn load_binary(file_name: &str, dir: &str) -> Vec<u8> {
    let path = std::path::Path::new(dir)
        .join("assets")
        .join(file_name);
    let data = std::fs::read(path);

    match data {
        Ok(data) => {
            data
        }
        Err(e) => {
            panic!("Failed load_binary {} {}", file_name, e);
        }
    }
}
