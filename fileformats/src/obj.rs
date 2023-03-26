//! https://en.wikipedia.org/wiki/Wavefront_.obj_file#File_format

use std::io::{BufRead};
use std::str::{FromStr, SplitWhitespace};

pub struct ObjModel {
    pub name: String,
    pub positions: Vec<[f32; 4]>,
    pub texture_coords: Vec<[f32; 2]>,
    pub normals: Vec<[f32; 4]>,
}

struct FaceIndexes {
    pos: usize,
    tex: usize,
    normal: usize
}

impl ObjModel {
    pub fn new() -> ObjModel {
        ObjModel {
            name: String::new(),
            positions: vec![],
            texture_coords: vec![],
            normals: vec![]
        }
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn parse(obj_file: impl BufRead) -> Vec<ObjModel> {
        let mut models = vec![];
        let mut current_model = ObjModel::new();

        for line in obj_file.lines() {
            let line = line.unwrap();
            if line.is_empty() { continue; }  // Skip empty lines.

            let mut line = line.split_whitespace();
            let discriminator = line.next().unwrap();

            match discriminator {
                // The beginning of a new object definition. o <name>
                "o" => {
                    if !current_model.is_empty(){
                        models.push(current_model);
                    }
                    current_model = ObjModel::new();
                    current_model.name.push_str(read_str(&mut line));
                }
                // A vertex position. v <x> <y> <z>
                "v" => {
                    current_model.positions.push([read_float(&mut line), read_float(&mut line), read_float(&mut line), 1.0]);
                },
                // A texture coordinate. vt <u> <v>
                "vt" => {
                    current_model.texture_coords.push([read_float(&mut line), read_float(&mut line)]);
                }
                // A normal vector. v <x> <y> <z>
                "vn" => {
                    current_model.normals.push([read_float(&mut line), read_float(&mut line), read_float(&mut line), 0.0]);
                }
                // Skip any lines with an unrecognised first character
                &_ => {

                }
            }
        }

        // Include the last object
        if !current_model.is_empty(){
            models.push(current_model);
        }

        models
    }

    /// Convert all faces in the mesh into triangles.
    pub fn triangulate() {
        todo!()
    }

    /// Duplicate pos/uv/nor data and make each face vertex use a single index for all types of data.
    /// For example, (f 1/1/1 1/1/2) would become (f 1/1/1 2/2/2) with pos/uv 2 being a duplicate of 1.
    /// This allows the face indices to be used directly as an index buffer for passing vertices to the gpu.
    /// Vertices will still be reused when possible (one vertex used in multiple faces with the same data each time will not be duplicated).
    pub fn unmerge_indices() {
        todo!()
    }
}

fn read_float(line: &mut SplitWhitespace) -> f32 {
    f32::from_str(line.next().unwrap()).unwrap()
}

fn read_str<'a>(line: &mut SplitWhitespace<'a>) -> &'a str {
    line.next().unwrap()
}
