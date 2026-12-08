use super::review::runs_git_commit;

#[test]
fn git_commit_recognised_among_words() {
    for command in [
        "git commit",
        "git commit -m 'docs: change'",
        "git add --all && git commit -m change",
        "cd /repository && git  commit",
    ] {
        assert!(runs_git_commit(command), "{command:?} runs git commit");
    }
    for command in [
        "git status",
        "git commit-tree HEAD^{tree}",
        "git log --grep commit",
        "echo 'git commit'",
    ] {
        assert!(
            !runs_git_commit(command),
            "{command:?} does not run git commit",
        );
    }
}
