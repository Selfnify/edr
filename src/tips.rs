const RULES: &[(&str, &str)] = &[
    ("Address already in use", "another edr make or edr receive is already running on this port. Stop it with Ctrl+C, then try again."),
    ("no share with ID", "check the ID. Both devices must be on the same Wi-Fi or LAN, or pass --host <ip> to skip discovery."),
    ("the share was not accepted", "the ID is wrong or the share was stopped. Ask the sharing device for its current ID."),
    ("the share ID must be 5 digits", "a share ID is 5 digits, for example: edr connect 48213"),
    ("Connection refused", "nothing is listening at that address. Start edr make on the other device first."),
    ("actively refused", "nothing is listening at that address. Start edr make on the other device first."),
    ("No route to host", "the other device cannot be reached from this network. Check the IP and that both devices are on the same network."),
    ("timed out", "the other device did not answer. Check that it is on the same network and its firewall allows edr."),
    ("cannot reach", "check the IP address, make sure the sharing device is running edr make, and that ports 7878 (TCP) and 7879 (UDP) are open on its firewall. The connecting device must also allow incoming TCP on port 7880."),
    ("Connection reset", "the other device dropped the connection. Make sure both sides are still running, then try again."),
    ("connection closed", "the other device closed the connection early. Make sure both sides are still running, then try again."),
    ("did not confirm where to save", "the other device stopped before answering. Run edr connect again."),
    ("unexpected reply from the other device", "one side may be running an older edr. Run edr update on both devices."),
    ("did not confirm", "that file did not finish on the other side. Try again."),
    ("changed while sending", "the file was still being written. Wait until it finishes, then send again."),
    ("size mismatch", "the copy did not match the original, so the original was kept. Try again."),
    ("refusing to copy", "the source and destination are the same folder. Choose a different destination."),
    ("--move needs --back-to-you", "add a destination, for example: edr send <folder> --back-to-you <dest> --move"),
    ("use either --to", "send over the network with --to <ip:port>, or copy on this laptop with --back-to-you <folder>."),
    ("Access is denied", "Windows has edr locked. Close any other window running edr, then try again."),
    ("cargo was not found", "install Rust from https://rustup.rs, or run the install command from the README again."),
    ("update failed", "check your internet connection, then run edr update again."),
    ("No such file or directory", "that path does not exist. Check the spelling, or drag the folder into the terminal."),
    ("does not exist", "that path does not exist. Check the spelling, or drag the folder into the terminal."),
    ("Permission denied", "edr does not have permission for that path. Pick a folder you own, or check its permissions."),
    ("cannot create", "check that the destination is writable and has free space."),
    ("cannot open", "check that the file exists and you can read it."),
    ("cannot read", "check the path is spelled correctly and that you can read it."),
    ("input closed", "type your answer and press Enter. Run the command in a terminal, not from a script with no input."),
];

pub fn for_message(message: &str) -> Option<&'static str> {
    RULES
        .iter()
        .find(|(needle, _)| message.contains(needle))
        .map(|(_, tip)| *tip)
}
