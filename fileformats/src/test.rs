use std::io::{BufReader, Cursor};
use crate::obj::ObjModel;

const OBJ_TEXT: &str = "
# Comment
mtllib cube.mtl
o Example_Model.001
v 0.900000 0.900000 -1.000000
v 0.900000 1.000000 -0.900000
vt 0.137500 0.512500
vt 0.362500 0.512500
vn -0.0802 -0.9935 -0.0802
vn 0.0802 -0.9935 -0.0802
vn 0.0802 -0.9935 0.0802
s 1
f 1/1/1 2/2/2 3/2/3
";

#[test]
fn obj_parsing() {
    let result = ObjModel::parse(BufReader::new(Cursor::new(OBJ_TEXT)));

    let mut expected = ObjModel::new();
    expected.name = String::from("Example_Model.001");
    expected.positions = vec![[0.900000, 0.900000, -1.000000, 1.0], [0.900000, 1.000000, -0.900000, 1.0]];
    expected.texture_coords = vec![[0.137500, 0.512500], [0.362500, 0.512500]];
    expected.normals = vec![[-0.0802, -0.9935, -0.0802, 0.0], [0.0802, -0.9935, -0.0802, 0.0], [0.0802, -0.9935, 0.0802, 0.0]];

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].name, expected.name);
    assert_eq!(result[0].positions, expected.positions);
    assert_eq!(result[0].texture_coords, expected.texture_coords);
    assert_eq!(result[0].normals, expected.normals);
}
