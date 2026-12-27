fn main() {
    let source = "../../libs/hbb_common/protos/rendezvous.proto";
    println!("cargo:rerun-if-changed={source}");
    protobuf_codegen::Codegen::new()
        .pure()
        .include("../../libs/hbb_common/protos")
        .input(source)
        .customize(protobuf_codegen::Customize::default().tokio_bytes(true))
        .cargo_out_dir("protos")
        .run_from_script();
}
