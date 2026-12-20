use aegis_viz::HalfSpace;

fn unit_cube() -> [HalfSpace; 6] {
    [
        HalfSpace {
            normal: [1.0, 0.0, 0.0],
            offset: 1.0,
        },
        HalfSpace {
            normal: [-1.0, 0.0, 0.0],
            offset: 0.0,
        },
        HalfSpace {
            normal: [0.0, 1.0, 0.0],
            offset: 1.0,
        },
        HalfSpace {
            normal: [0.0, -1.0, 0.0],
            offset: 0.0,
        },
        HalfSpace {
            normal: [0.0, 0.0, 1.0],
            offset: 1.0,
        },
        HalfSpace {
            normal: [0.0, 0.0, -1.0],
            offset: 0.0,
        },
    ]
}
