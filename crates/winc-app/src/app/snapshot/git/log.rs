//! Git 日志标签的测试：提交图、长说明的悬停、筛选、提交菜单、比较、标签与点选提交图。

use super::*;

/// 在列表中无法完整显示的长说明，用于检查截短与悬停提示。
const LONG_SUBJECT: &str = "重构：把登录、注册、找回密码三处各写一遍的表单校验收拢到一个模块里，错误提示统一走本地化表，顺带删掉早就不用的旧接口和它们的测试";

/// 在 `history_repo` 上追加一次使用 [`LONG_SUBJECT`] 的提交，返回打开日志后该提交所在的行。
fn long_subject_row(app: &mut App, root: &Path) -> usize {
    git_in(
        root,
        &[
            "-c",
            "user.name=张伟",
            "-c",
            "user.email=zhang@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            LONG_SUBJECT,
        ],
    );
    app.git_refresh();
    app.run_action(Action::GitShowLog);
    paint(app);
    let view = app.editor.active().unwrap().log.as_deref().unwrap();
    view.commits
        .iter()
        .position(|c| c.subject == LONG_SUBJECT)
        .unwrap()
}

/// 将鼠标移到日志列表第 `row` 行的说明上，并重新绘制一帧。
fn hover_log_row(app: &mut App, row: usize) {
    let (rect, _) = *app
        .hits
        .log
        .iter()
        .find(|(_, t)| *t == crate::app::git::log::LogTarget::Row(row))
        .unwrap();
    app.on_mouse_move(rect.x + 200.0, rect.y + rect.h / 2.0);
    paint(app);
}

/// 截图：日志标签，浅色、深色各一张（`log-light`、`log-dark`）。
#[test]
#[ignore]
fn shoot_git_log() {
    for dark in [false, true] {
        let theme = if dark { "dark" } else { "light" };
        let Some((mut app, root)) = history_app(&format!("git-log-shot-{theme}"), 40, dark) else {
            return;
        };
        app.run_action(Action::GitShowLog);
        paint(&mut app);
        // 选中带说明正文的提交。
        let row = app
            .editor
            .active()
            .unwrap()
            .log
            .as_deref()
            .unwrap()
            .commits
            .iter()
            .position(|c| c.subject.starts_with("登录：失败"))
            .unwrap();
        app.select_log_row(row);
        shoot(&mut app, &format!("log-{theme}"));

        // 在详情中选中正文的一段（可以选中并复制）。
        paint(&mut app);
        let body = app.git.log.runs[1].clone();
        let point = |ch| body.point(ch);
        app.git.log.text_sel = Some((point(2), point(body.edges.len() - 3)));
        shoot(&mut app, &format!("log-select-{theme}"));
        app.git.log.text_sel = None;

        // ⌘ 单击另一个提交：合并查看两者的改动。
        let newer = app
            .editor
            .active()
            .unwrap()
            .log
            .as_deref()
            .unwrap()
            .commits
            .iter()
            .position(|c| c.subject == "启动日志写到文件里")
            .unwrap();
        app.pointer.modifiers = command_modifiers();
        app.press_log(crate::app::git::log::LogTarget::Row(newer));
        app.pointer.modifiers = ModifiersState::empty();
        shoot(&mut app, &format!("log-compare-{theme}"));
        app.clear_log_compare();

        // 按说明筛选「登录」，再按作者筛选：不绘制提交图，下拉框使用淡强调色背景，
        // 末尾是「清除筛选」。
        app.press_log(crate::app::git::log::LogTarget::Search);
        app.edit_field(|f| f.insert("登录"));
        app.change_log_query(|q| q.authors = vec!["Alice Chen".into()]);
        app.select_log_row(0);
        shoot(&mut app, &format!("log-filter-{theme}"));

        // 筛选结果为空：不绘制详情一栏，提示在整个标签中居中。
        app.change_log_query(|q| q.text = "没有这样的说明".into());
        shoot(&mut app, &format!("log-empty-{theme}"));
        app.change_log_query(|q| q.text = "登录".into());

        // 工作区有改动时，最上方增加一行「未提交的更改」，并在 `HEAD` 的车道上绘制空心圆。
        app.git.log.filter.set_text("");
        app.change_log_query(|q| {
            q.text.clear();
            q.authors.clear();
        });
        std::fs::write(root.join("README.md"), "changed\n").unwrap();
        app.git_refresh();
        shoot(&mut app, &format!("log-uncommitted-{theme}"));

        // 文件历史。
        app.focus = Focus::Editor;
        app.git_file_history(&root.join("src/main.rs"));
        paint(&mut app);
        shoot(&mut app, &format!("log-history-{theme}"));
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// 截图：提交图、悬停时展开的长说明、拖宽的详情（`log-graph-light`、`log-graph-dark`）。
#[test]
#[ignore]
fn shoot_log_graph() {
    use crate::app::git::log::LogTarget;

    for dark in [false, true] {
        let theme = if dark { "dark" } else { "light" };
        let Some((mut app, root)) = history_app(&format!("git-log-graph-{theme}"), 40, dark) else {
            return;
        };
        let long = long_subject_row(&mut app, &root);
        hover_log_row(&mut app, long);
        app.overlays.tooltip.since = Some(
            std::time::Instant::now()
                - crate::theme::TOOLTIP_DELAY
                - crate::app::animation::TOOLTIP_FADE,
        );
        shoot(&mut app, &format!("log-graph-{theme}"));
        app.overlays.tooltip.since = None;

        // 指针位于合并提交分出的那段线上：这条线高亮并显示手形指针，提示点击后跳转到的提交。
        let (merge, line) = {
            let v = app.editor.active().unwrap().log.as_deref().unwrap();
            let merge = v.commits.iter().position(|c| c.parents.len() == 2).unwrap();
            let tip = v
                .commits
                .iter()
                .position(|c| c.subject == "登录：失败三次后锁定")
                .unwrap();
            (merge, v.graph[tip].line)
        };
        let (rect, _) = *app
            .hits
            .log
            .iter()
            .find(|(_, t)| *t == LogTarget::Line(merge, line))
            .unwrap();
        app.on_mouse_move(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        paint(&mut app);
        app.overlays.tooltip.since = Some(
            std::time::Instant::now()
                - crate::theme::TOOLTIP_DELAY
                - crate::app::animation::TOOLTIP_FADE,
        );
        shoot(&mut app, &format!("log-line-{theme}"));
        app.overlays.tooltip.since = None;
        app.set_hover(Hover::Log(LogTarget::Divider));
        app.git.log.details_w = Some(460.0);
        shoot(&mut app, &format!("log-divider-{theme}"));
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// 两个工作树共享同一提交时，详情缓存和打开的差异必须使用选中行的工作树。
#[test]
fn merged_log_opens_files_in_the_selected_worktree() {
    use crate::app::git::log::LogTarget;

    let Some((mut app, root)) = git_app("git-log-shared-commit", false) else {
        return;
    };
    git_in(&root, &["worktree", "add", "-q", "--detach", "other"]);
    let other = root.join("other");
    app.run_action(Action::GitShowLog);
    app.set_log_repositories(vec![root.clone(), other.clone()]);
    git_wait(&mut app, |app| {
        app.log_view().is_some_and(|v| v.commits.len() == 2)
    });
    let view = app.log_view().unwrap();
    assert_eq!(view.commits[0].oid, view.commits[1].oid);
    git_wait(&mut app, |app| app.log_file(0).is_some());
    let relative = app
        .log_file(0)
        .unwrap()
        .path
        .strip_prefix(&root)
        .unwrap()
        .to_owned();
    for (row, path) in [(1, &other), (0, &root), (1, &other)] {
        app.select_log_row(row);
        git_wait(&mut app, |app| app.log_file(0).is_some());
        assert_eq!(app.log_file(0).unwrap().path, path.join(&relative));
    }
    app.press_log(LogTarget::File(0));
    git_wait(&mut app, |app| app.log_diff_tree_source().is_some());
    assert_eq!(app.log_diff_tree_source().unwrap().1, other);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_open_log_follows_new_commits_and_moved_remote_branches() {
    use winc_editor::git::Ref;

    let Some((mut app, root)) = history_app("git-log-follow", 10, false) else {
        return;
    };
    app.run_action(Action::GitShowLog);
    paint(&mut app);
    let first = |app: &App| {
        let log = app.editor.active().unwrap().log.as_deref().unwrap();
        log.commits.first().cloned().unwrap()
    };

    // 默认设置下新打开的日志展示全部分支，并自动定位到当前分支的 `HEAD`。
    let log = app.editor.active().unwrap().log.as_deref().unwrap();
    assert!(log.query.branches.is_empty());
    assert!(
        log.commits
            .iter()
            .any(|c| c.subject == "配置：加入调试开关")
    );
    let head_oid = app.git.status.as_ref().and_then(|s| s.oid.clone());
    assert_eq!(
        log.details.as_ref().map(|d| d.oid.as_str()),
        head_oid.as_deref()
    );

    // 提交后无需手动刷新，新提交出现在最上方。
    git_in(&root, &["commit", "-q", "--allow-empty", "-m", "新的提交"]);
    app.git_refresh();
    paint(&mut app);
    assert_eq!(first(&app).subject, "新的提交");

    // 推送只移动远程分支、`HEAD` 不变：日志同样重新读取，远程分支标在新提交上。
    git_in(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    app.git_refresh();
    paint(&mut app);
    let remote = Ref::Remote("origin/main".into());
    assert!(first(&app).refs.contains(&remote), "{:?}", first(&app).refs);

    // 关闭「默认展示全部分支」设置后，新打开的日志仅展示当前分支。
    app.run_action(Action::CloseTab);
    app.config.git_log_all_branches = Some(false);
    app.run_action(Action::GitShowLog);
    paint(&mut app);
    let log = app.editor.active().unwrap().log.as_deref().unwrap();
    assert_eq!(log.query.branches, ["HEAD"]);
    assert!(
        log.commits
            .iter()
            .all(|c| c.subject != "配置：加入调试开关")
    );
    let _ = std::fs::remove_dir_all(&root);
}
/// 日志里选中别的分支上的几个提交，一起拣选到当前分支，按从旧到新的顺序应用；合并提交和已经在
/// 当前分支上的提交不能一起拣选。
#[test]
fn several_selected_commits_are_cherry_picked_together() {
    let Some((mut app, root)) = git_app("git-log-cherry-pick-many", false) else {
        return;
    };
    let main = app.current_branch_label();
    git_in(&root, &["switch", "-q", "-c", "side"]);
    for name in ["one", "two"] {
        std::fs::write(root.join(format!("{name}.txt")), name).unwrap();
        git_in(&root, &["add", "."]);
        git_in(&root, &["commit", "-q", "-m", name]);
    }
    git_in(&root, &["switch", "-q", &main]);
    app.git_refresh();
    assert!(show_all_log(&mut app));
    paint(&mut app);
    let oids: Vec<String> = {
        let view = app.log_view().unwrap();
        ["two", "one"]
            .map(|subject| view.commits.iter().find(|c| c.subject == subject).unwrap())
            .map(|c| c.oid.clone())
            .to_vec()
    };
    app.open_context_menu(MenuTarget::LogCommits(oids.clone()), (0.0, 0.0));
    assert_eq!(menu_commands(&app)[0], (MenuCommand::LogCherryPick, true));
    app.run_menu_command(MenuCommand::LogCherryPick);
    let log = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["log", "--format=%s", "-2"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&log.stdout), "two\none\n");
    let _ = std::fs::remove_dir_all(&root);
}

/// 引用弹窗打开时行间保留间距，且指针进入弹窗后清除下层提交行悬停，不再穿透触发提示框。
#[test]
fn refs_popover_blocks_underneath_hover_and_spaces_rows() {
    let Some((mut app, root)) = history_app("git-log-refs-popover", 10, false) else {
        return;
    };
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
    };
    git(&["branch", "extra-branch", "HEAD"]);
    assert!(show_all_log(&mut app));
    paint(&mut app);

    let oid = app
        .log_view()
        .unwrap()
        .commits
        .iter()
        .find(|c| c.labels().len() >= 2)
        .unwrap()
        .oid
        .clone();
    app.open_log_refs_popover_for_oid(&oid);
    paint(&mut app);

    let popover = app.git.log.refs_popover.clone().unwrap();
    let rows: Vec<Rect> = popover
        .hits
        .iter()
        .filter(|(_, hit)| matches!(hit, crate::app::git::log::RefPopoverHit::Row(_)))
        .map(|(rect, _)| *rect)
        .collect();
    assert!(rows.len() >= 2, "应列出多个引用行");
    assert!(
        rows[1].y > rows[0].bottom(),
        "相邻引用行之间应有间隙：first={:?}, second={:?}",
        rows[0],
        rows[1]
    );

    // 模拟此前悬停在下层提交行，再移入弹窗第二行：下层 hover 必须清为 None。
    app.pointer.hover = Hover::Log(crate::app::git::log::LogTarget::Row(3));
    let target = (rows[1].x + 20.0, rows[1].y + rows[1].h / 2.0);
    app.on_mouse_move(target.0, target.1);
    assert_eq!(app.pointer.hover, Hover::None);
    assert_eq!(app.hover_at(target.0, target.1), Hover::None);
    shoot_if_asked(&mut app, "log-refs-popover");

    let _ = std::fs::remove_dir_all(&root);
}

/// 日志提交右键「与本地工作区比较」列出改动文件，打开的差异右侧直接可编辑，已删除文件正常展示。
#[test]
fn compare_commit_with_worktree_opens_editable_diff() {
    let Some((mut app, root)) = history_app("git-log-compare-worktree", 3, false) else {
        return;
    };
    let tracked = root.join("file-1.txt");
    let deleted = root.join("file-2.txt");
    std::fs::write(&tracked, "committed\n").unwrap();
    std::fs::write(&deleted, "to-delete\n").unwrap();
    git_in(&root, &["add", "."]);
    git_in(&root, &["commit", "-q", "-m", "base files"]);

    // 工作区修改 file-1.txt 并删除 file-2.txt。
    std::fs::write(&tracked, "local edited\n").unwrap();
    std::fs::remove_file(&deleted).unwrap();

    assert!(show_all_log(&mut app));
    let oid = app
        .log_view()
        .unwrap()
        .commits
        .iter()
        .find(|c| c.subject == "base files")
        .unwrap()
        .oid
        .clone();

    app.open_context_menu(MenuTarget::LogCommit(oid.clone()), (0.0, 0.0));
    assert!(
        menu_commands(&app).contains(&(MenuCommand::LogCompareWorktree, true)),
        "提交右键菜单应包含「与本地工作区比较」"
    );
    app.run_menu_command(MenuCommand::LogCompareWorktree);

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        app.poll_git();
        if app
            .log_view()
            .and_then(|v| v.compare.as_ref())
            .and_then(|c| c.files.as_ref())
            .is_some()
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let compare = app.log_view().unwrap().compare.as_ref().unwrap().clone();
    assert!(compare.worktree);
    assert_eq!(compare.from, oid);
    assert!(compare.to.is_empty());
    let files = compare.files.as_ref().expect("compare files should load");
    let tracked_idx = files
        .iter()
        .position(|f| f.path == tracked)
        .expect("modified file should be listed");
    let deleted_idx = files
        .iter()
        .position(|f| f.path == deleted)
        .expect("deleted file should be listed");

    // 渲染比较详情（确保空 `compare.to` 与工作区徽章路径正常绘制）。
    paint(&mut app);

    // 打开已修改文件的差异：右侧为本地工作区文件且可编辑。
    app.run_log_file_command(MenuCommand::GitShowDiff, tracked_idx, tracked.clone());
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        app.poll_git();
        if app.editor.active().and_then(|d| d.diff.as_ref()).is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let diff = app
        .editor
        .active()
        .and_then(|d| d.diff.as_ref())
        .expect("modified file diff should open");
    assert!(diff.old.path.is_none());
    assert_eq!(diff.old.text.to_string(), "committed\n");
    assert_eq!(diff.new.path.as_deref(), Some(tracked.as_path()));
    assert!(!diff.new.missing);
    assert_eq!(diff.new.text.to_string(), "local edited\n");

    // 切换到工作区已删除的文件：右侧标记缺失且不可编辑，不报错。
    app.open_log_diff_file(deleted_idx);
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        app.poll_git();
        if app
            .editor
            .active()
            .and_then(|d| d.diff.as_ref())
            .is_some_and(|d| d.new.missing)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let diff = app
        .editor
        .active()
        .and_then(|d| d.diff.as_ref())
        .expect("deleted file diff should open");
    assert_eq!(diff.old.text.to_string(), "to-delete\n");
    assert!(diff.new.missing);
    assert!(diff.new.path.is_none());

    let _ = std::fs::remove_dir_all(&root);
}

/// 按住 Shift 选择跨分支提交时，详情汇总整个选中区间的改动。
#[test]
fn selecting_a_log_range_across_branches_merges_its_changes() {
    let Some((mut app, root)) = history_app("git-log-branch-range", 10, false) else {
        return;
    };
    assert!(show_all_log(&mut app));
    let id = app.log_doc().unwrap().id;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.log_view().is_some_and(|view| view.complete) {
        app.load_log(id);
        paint(&mut app);
        assert!(
            Instant::now() < deadline,
            "log history did not finish loading"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let view = app.log_view().unwrap();
    let row = |subject: &str| {
        view.commits
            .iter()
            .position(|commit| commit.subject == subject)
            .unwrap()
    };
    let (top, bottom) = (row("配置：加入调试开关"), row("登录：失败三次后锁定"));
    assert!(top < bottom);
    assert!(
        (top..bottom).any(|i| view.commits[i].parents.first() != Some(&view.commits[i + 1].oid)),
        "the selected rows should cross a branch"
    );

    app.select_log_row(top);
    app.extend_log_selection(bottom);
    let deadline = Instant::now() + Duration::from_secs(10);
    while app
        .log_view()
        .and_then(|view| view.compare.as_ref())
        .and_then(|compare| compare.files.as_ref())
        .is_none()
    {
        paint(&mut app);
        assert!(
            Instant::now() < deadline,
            "merged commit changes did not load"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    let view = app.log_view().unwrap();
    let compare = view.compare.as_ref().unwrap();
    assert_eq!(compare.commits, Some(bottom - top + 1));
    let files = compare.files.as_ref().unwrap();
    for path in ["src/config.rs", "src/main.rs", "README.md", "src/login.rs"] {
        assert!(
            files.iter().any(|file| file.path == root.join(path)),
            "merged changes should include {path}"
        );
    }

    let _ = std::fs::remove_dir_all(&root);
}

/// Git 日志左侧竖栏渲染全部 10 个按钮，支持一键定位 HEAD 及全部展开/折叠分支树。
#[test]
fn log_left_rail_locates_head_and_folds_branch_tree() {
    use crate::app::git::log::LogTarget;

    let Some((mut app, root)) = history_app("git-log-left-rail", 5, false) else {
        return;
    };
    git_in(&root, &["branch", "feat/nested-demo", "HEAD"]);
    app.git_refresh();
    assert!(show_all_log(&mut app));
    paint(&mut app);

    for target in [
        LogTarget::Refresh,
        LogTarget::Fetch,
        LogTarget::CompareWorktree,
        LogTarget::CherryPick,
        LogTarget::Columns,
        LogTarget::BranchesToggle,
        LogTarget::DetailsToggle,
        LogTarget::LocateHead,
        LogTarget::BranchesExpandAll,
        LogTarget::BranchesCollapseAll,
    ] {
        assert!(
            app.hits.log.iter().any(|(_, t)| *t == target),
            "左侧竖栏应包含按钮 {target:?}"
        );
    }

    // 视图与列选项菜单包含「仅第一父提交」，切换后立即更新 LogQuery::first_parent。
    assert!(app.log_columns_menu().iter().any(|e| matches!(
        e,
        crate::app::input::context_menu::MenuEntry::Item(MenuCommand::LogFirstParent, true)
    )));
    app.open_context_menu(MenuTarget::LogColumns, (0.0, 0.0));
    app.run_menu_command(MenuCommand::LogFirstParent);
    assert!(app.log_view().unwrap().query.first_parent);

    // 选中较早的提交后点「定位到当前 HEAD」，应立即回到 HEAD 行。
    let head = app.log_view().unwrap().head_row().expect("HEAD row");
    let older = app.log_view().unwrap().commits.len() - 1;
    assert_ne!(head, older);
    app.select_log_row(older);
    assert_eq!(app.log_view().unwrap().selected, Some(older));
    app.press_log(LogTarget::LocateHead);
    assert_eq!(app.log_view().unwrap().selected, Some(head));

    // 全部折叠后再全部展开，嵌套分支应随之收起和露出。
    app.press_log(LogTarget::BranchesCollapseAll);
    let collapsed = app.log_branch_rows().len();

    // 快速再点同一个分组仍应切换折叠状态，不走分支的双击签出。
    paint(&mut app);
    let (band, _) = app
        .hits
        .log
        .iter()
        .find(|(_, t)| *t == LogTarget::BranchRow(0))
        .unwrap();
    let point = (band.x + 10.0, band.y + band.h / 2.0);
    click(&mut app, point);
    assert!(app.log_branch_rows().len() > collapsed);
    paint(&mut app);
    click(&mut app, point);
    assert_eq!(app.log_branch_rows().len(), collapsed);

    app.press_log(LogTarget::BranchesExpandAll);
    let expanded = app.log_branch_rows().len();
    assert!(
        expanded > collapsed,
        "全部展开后行数应多于全部折叠：collapsed={collapsed}, expanded={expanded}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// 刷新日志命令只在焦点位于日志视图时可用，且在两套预设中按平台绑定（macOS `⌘R`、其他系统 `F5`）。
#[test]
fn git_refresh_log_action_scoped_to_log_view_and_bound_in_presets() {
    use crate::keymap::{Action, Context, KeyCode, Lookup, Mods, Os, Preset, Stroke, lookup};

    // 两套预设在 macOS 上以 `⌘R`、Windows/Linux 上以 `F5` 绑定到编辑区范围，且早于全局替换。
    let cmd_r = Stroke {
        key: KeyCode::Char('r'),
        mods: Mods::META,
    };
    let f5 = Stroke {
        key: KeyCode::F(5),
        mods: Mods::NONE,
    };
    for preset in [Preset::Idea, Preset::VsCode, Preset::Eclipse] {
        let mac = preset.bindings(Os::Mac);
        let Lookup::Run(actions) = lookup(&mac, cmd_r, None, Context::Editor) else {
            panic!("expected cmd+r to resolve in Editor context for {preset:?}");
        };
        assert_eq!(actions.first(), Some(&Action::GitRefreshLog));
        assert!(
            !matches!(
                lookup(&mac, cmd_r, None, Context::Terminal),
                Lookup::Run(ref a) if a.contains(&Action::GitRefreshLog)
            ),
            "GitRefreshLog should not fire in Terminal"
        );

        let win = preset.bindings(Os::Windows);
        assert_eq!(
            lookup(&win, f5, None, Context::Editor),
            Lookup::Run(vec![Action::GitRefreshLog])
        );
    }

    let Some((mut app, root)) = history_app("git-log-refresh-shortcut", 2, false) else {
        return;
    };
    assert!(show_all_log(&mut app));
    app.set_focus(app.log_focus());
    assert!(app.action_available(Action::GitRefreshLog));

    // 在外部新增提交和工作树后，执行刷新日志命令应同时更新提交列表与工作树列表。
    let before_commits = app.log_view().unwrap().commits.len();
    git_in(
        &root,
        &[
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=tester@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "refresh-check",
        ],
    );
    let wt_dir = root.with_file_name(format!(
        "{}-wt",
        root.file_name().unwrap().to_string_lossy()
    ));
    git_in(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "wt-refresh",
            wt_dir.to_str().unwrap(),
            "HEAD",
        ],
    );
    assert!(app.run_action(Action::GitRefreshLog));
    assert_eq!(app.log_view().unwrap().commits.len(), before_commits + 1);
    assert!(
        app.git
            .worktrees
            .iter()
            .any(|w| w.branch() == Some("wt-refresh"))
    );

    // 焦点移入筛选框、终端或普通文件标签后，刷新日志命令不可用。
    app.set_focus(Focus::LogFilter);
    assert!(!app.action_available(Action::GitRefreshLog));
    app.set_focus(Focus::Terminal);
    assert!(!app.action_available(Action::GitRefreshLog));
    assert!(app.run_action(Action::NewFile));
    app.set_focus(Focus::Editor);
    assert!(!app.action_available(Action::GitRefreshLog));

    let _ = std::fs::remove_dir_all(&wt_dir);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reloading_log_keeps_a_selected_commit_beyond_the_first_batch() {
    use std::fmt::Write as _;
    use std::io::Write;
    use std::process::Stdio;

    let root = search_folder("git-log-refresh-selected-old");
    if !make_repo(&root) {
        return;
    }
    // 一次创建足以跨过日志分页边界的线性历史，避免为每条提交单独启动 Git。
    let mut history = String::new();
    for index in 0..510 {
        let message = format!("history-{index}");
        let timestamp = 1_700_000_000 + index;
        writeln!(
            history,
            "commit refs/heads/history-test\nmark :{}\ncommitter Tester <tester@example.com> {timestamp} +0000\ndata {}\n{message}",
            index + 1,
            message.len()
        )
        .unwrap();
        if index == 0 {
            history.push_str("from refs/heads/main\n");
        } else {
            writeln!(history, "from :{index}").unwrap();
        }
        history.push('\n');
    }
    history.push_str("reset refs/heads/main\nfrom :510\n\n");
    let mut import = Command::new(git_program())
        .arg("-C")
        .arg(&root)
        .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    import
        .stdin
        .take()
        .unwrap()
        .write_all(history.as_bytes())
        .unwrap();
    assert!(import.wait().unwrap().success());
    git_in(&root, &["branch", "-D", "history-test"]);
    let Some((mut app, root)) = open_git_app(&root, false) else {
        return;
    };
    assert!(show_all_log(&mut app));
    let id = app.log_doc().unwrap().id;
    let ready = |app: &App| app.log_view().is_some_and(|v| !v.stale && !v.is_loading());
    for branches in [Vec::new(), vec!["HEAD".to_owned()]] {
        app.change_log_query(|query| query.branches = branches);
        git_wait(&mut app, ready);
        app.load_log(id);
        git_wait(&mut app, |app| app.log_view().is_some_and(|v| v.complete));
        let view = app.log_view().unwrap();
        let row = view.commits.len() - 6;
        let oid = view.commits[row].oid.clone();
        app.select_log_row(row);

        app.reload_log(id);
        // 刷新时旧行仍在显示，须等新一批到达后再检查选中项。
        git_wait(&mut app, ready);
        assert_eq!(app.log_view().unwrap().selected_oid(), Some(oid.as_str()));
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn log_image_diff_keeps_the_old_preview_when_the_new_image_is_corrupt() {
    let root = search_folder("git-log-image-diff");
    if !make_repo(&root) {
        return;
    }
    let path = root.join("image.png");
    write_png(
        &path,
        &Snapshot {
            pixels: vec![0xff_336699; 6],
            width: 3,
            height: 2,
        },
    )
    .unwrap();
    git_in(&root, &["add", "image.png"]);
    git_in(&root, &["commit", "-qm", "add image"]);
    fs::write(&path, b"invalid image").unwrap();
    git_in(&root, &["commit", "-qm", "break image", "--", "image.png"]);
    let Some((mut app, root)) = open_git_app(&root, false) else {
        return;
    };

    assert!(show_all_log(&mut app));
    let row = app
        .log_view()
        .unwrap()
        .commits
        .iter()
        .position(|commit| commit.subject == "break image")
        .unwrap();
    app.select_log_row(row);
    app.run_log_file_command(MenuCommand::GitShowDiff, 0, path.clone());
    let deadline = Instant::now() + Duration::from_secs(5);
    let view = loop {
        app.poll_git();
        if let Some(view) = app.editor.active().and_then(|doc| doc.diff.as_deref()) {
            break view;
        }
        assert!(Instant::now() < deadline, "image diff did not open");
        std::thread::sleep(Duration::from_millis(10));
    };
    let image = view.image.as_ref().unwrap();
    let old = image.sides[0].picture().unwrap();
    assert_eq!((old.width, old.height), (3, 2));
    assert!(matches!(
        &image.sides[1],
        winc_editor::diff_view::ImageSide::Unavailable(_)
    ));
    assert_eq!(view.file_path(), Some(path.as_path()));
    assert!(view.editable_path(0).is_none() && view.editable_path(1).is_none());
    let _ = fs::remove_dir_all(&root);
}

/// 在测试仓库中运行 `git` 并返回去掉首尾空白的标准输出，失败时 panic。
fn git_stdout(root: &Path, args: &[&str]) -> String {
    let out = Command::new(git_program())
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// 分支面板中引用名为 `reference` 的各行下标（收藏区和正常分组会各有一行）。
fn branch_rows_for_ref(app: &App, reference: &str) -> Vec<usize> {
    let rows = app.log_branch_rows();
    (0..rows.len())
        .filter(|&i| app.log_reference(&rows[i]).as_deref() == Some(reference))
        .collect()
}

/// 分支面板第 `row` 行勾选框的中心点。
fn check_point(app: &App, row: usize) -> (f32, f32) {
    let (rect, _) = app
        .hits
        .log
        .iter()
        .find(|(_, t)| *t == crate::app::git::log::LogTarget::CheckBranch(row))
        .copied()
        .unwrap_or_else(|| panic!("missing checkbox hit for branch row {row}"));
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

/// 分支面板直接勾选本地与远端分支：收藏区和正常分组同状态，公共祖先只列一次；取消最后一个
/// 显式勾选恢复全部分支。勾选框的连击不会触发分支签出。
#[test]
fn branch_checkboxes_mix_local_and_remote_without_checking_out() {
    use crate::app::git::log::LogTarget;
    use winc_editor::git::BranchScope;

    let Some((mut app, root)) = history_app("git-log-branch-checkboxes", 10, false) else {
        return;
    };
    std::fs::write(root.join("main-only.txt"), "main\n").unwrap();
    git_in(&root, &["add", "main-only.txt"]);
    git_in(&root, &["commit", "-q", "-m", "主分支独有提交"]);
    app.git_refresh();
    assert!(show_all_log(&mut app));
    paint(&mut app);
    let original_head = git_stdout(&root, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(original_head, "main");

    let dev_index = app
        .git
        .branches
        .iter()
        .position(|b| !b.remote && b.name == "dev")
        .unwrap();
    app.toggle_favorite_branch(dev_index);
    paint(&mut app);
    let dev_rows = branch_rows_for_ref(&app, "refs/heads/dev");
    assert_eq!(dev_rows.len(), 2, "收藏区和正常分组应各列出 dev 一行");
    // 远程分支一组默认收起，点开分组标题。
    let remotes_row = (0..app.log_branch_rows().len())
        .find(|&i| {
            matches!(
                app.log_branch_rows()[i],
                crate::app::git::log::BranchRow::Remotes { .. }
            )
        })
        .unwrap();
    let (remotes_band, _) = *app
        .hits
        .log
        .iter()
        .find(|(_, t)| *t == LogTarget::BranchRow(remotes_row))
        .unwrap();
    click(
        &mut app,
        (remotes_band.x + 40.0, remotes_band.y + remotes_band.h / 2.0),
    );
    paint(&mut app);
    let remote_rows = branch_rows_for_ref(&app, "refs/remotes/origin/main");
    assert_eq!(remote_rows.len(), 1);

    let dev_point = check_point(&app, dev_rows[0]);
    click(&mut app, dev_point);
    paint(&mut app);
    {
        let view = app.log_view().unwrap();
        assert_eq!(view.query.branches, ["refs/heads/dev"]);
        assert_eq!(view.query.branch_scope, BranchScope::All);
        let rows = app.log_branch_rows();
        assert!(
            dev_rows
                .iter()
                .all(|&i| app.log_reference_matches(&rows[i], "refs/heads/dev")),
            "收藏区和正常分组的同一分支应同为选中状态"
        );
    }
    assert_eq!(
        git_stdout(&root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        original_head,
        "勾选分支不应签出"
    );

    let remote_row = remote_rows[0];
    let remote_point = check_point(&app, remote_row);
    click(&mut app, remote_point);
    paint(&mut app);
    {
        let view = app.log_view().unwrap();
        assert_eq!(
            view.query.branches,
            ["refs/heads/dev", "refs/remotes/origin/main"]
        );
        let subjects: Vec<&str> = view.commits.iter().map(|c| c.subject.as_str()).collect();
        assert!(subjects.contains(&"配置：加入调试开关"));
        assert!(
            subjects
                .iter()
                .any(|s| s.starts_with("登录：失败三次后锁定"))
        );
        assert!(!subjects.contains(&"主分支独有提交"));
        assert_eq!(
            subjects
                .iter()
                .filter(|s| **s == "配置：读取用户目录下的配置文件")
                .count(),
            1,
            "多个分支共有的祖先提交应只出现一次"
        );
        assert_eq!(
            subjects
                .iter()
                .filter(|s| **s == "合并分支 feature/login")
                .count(),
            1,
            "合并在选取的多个分支中只列一次"
        );
    }

    // 连击勾选框只切换勾选，不会落到分支行的双击签出上。
    let dev_point = check_point(&app, dev_rows[0]);
    click(&mut app, dev_point);
    click(&mut app, dev_point);
    paint(&mut app);
    assert_eq!(
        git_stdout(&root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        original_head
    );
    let mut branches = app.log_view().unwrap().query.branches.clone();
    assert_eq!(
        branches.len(),
        2,
        "连击两次应切回原有两个分支：{branches:?}"
    );
    assert!(branches.contains(&"refs/heads/dev".to_owned()));
    assert!(branches.contains(&"refs/remotes/origin/main".to_owned()));

    // 取消最后一个显式勾选：回到「全部」查询，主分支最新提交重新出现。
    for (row, reference) in [
        (dev_rows[0], "refs/heads/dev"),
        (remote_rows[0], "refs/remotes/origin/main"),
    ] {
        if !branches.iter().any(|b| b == reference) {
            continue;
        }
        paint(&mut app);
        let point = check_point(&app, row);
        click(&mut app, point);
        branches = app.log_view().unwrap().query.branches.clone();
    }
    assert!(
        branches.is_empty(),
        "取消全部勾选后 branches 应为空：{branches:?}"
    );
    let view = app.log_view().unwrap();
    assert_eq!(view.query.branch_scope, BranchScope::All);
    assert!(view.commits.iter().any(|c| c.subject == "主分支独有提交"));
    assert!(
        app.hits
            .log
            .iter()
            .filter(|(_, t)| matches!(t, LogTarget::CheckBranch(_)))
            .count()
            >= 2
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 行历史里勾选分支沿用单分支约束：勾另一个分支替换当前选择，再勾一次回到默认 HEAD。
#[test]
fn branch_checkboxes_keep_line_history_single_branch() {
    let Some((mut app, root)) = history_app("git-log-line-checkbox", 10, false) else {
        return;
    };
    app.run_action(Action::GitShowLog);
    paint(&mut app);
    app.git_file_history(&root.join("src/login.rs"));
    paint(&mut app);
    app.change_log_query(|q| q.lines = Some((1, 1)));
    paint(&mut app);
    assert!(app.log_line_history());
    let dev_row = branch_rows_for_ref(&app, "refs/heads/dev")[0];
    let main_row = branch_rows_for_ref(&app, "refs/heads/main")[0];
    paint(&mut app);
    let dev_point = check_point(&app, dev_row);
    click(&mut app, dev_point);
    paint(&mut app);
    assert_eq!(app.log_view().unwrap().query.branches, ["refs/heads/dev"]);
    let main_point = check_point(&app, main_row);
    click(&mut app, main_point);
    paint(&mut app);
    assert_eq!(app.log_view().unwrap().query.branches, ["refs/heads/main"]);
    let main_point = check_point(&app, main_row);
    click(&mut app, main_point);
    paint(&mut app);
    assert!(app.log_view().unwrap().query.branches.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// 筛选另一个分支时从右键拣选单条提交：目标取实际检出的本地分支「main」，写入后保留筛选并
/// 刷新 HEAD；成功后再确认分支已变化的情况会被拒绝。
#[test]
fn single_cherry_pick_targets_checked_out_branch_and_keeps_filter() {
    use crate::app::git::log::LogConfirmed;
    use winc_editor::git::BranchScope;

    let Some((mut app, root)) = git_app("git-log-cherry-single", false) else {
        return;
    };
    git_in(&root, &["switch", "-q", "-c", "side"]);
    std::fs::write(root.join("side.txt"), "side\n").unwrap();
    git_in(&root, &["add", "side.txt"]);
    git_in(&root, &["commit", "-q", "-m", "side change"]);
    let side_oid = git_stdout(&root, &["rev-parse", "HEAD"]);
    git_in(&root, &["switch", "-q", "main"]);
    let main_before = git_stdout(&root, &["rev-parse", "HEAD"]);
    app.git_refresh();
    assert!(show_all_log(&mut app));
    app.change_log_query(|q| {
        q.branches = vec!["refs/heads/side".to_owned()];
        q.branch_scope = BranchScope::All;
    });
    paint(&mut app);
    let view = app.log_view().unwrap();
    assert!(
        view.commits.iter().any(|c| c.subject == "side change"),
        "日志应已按 side 筛选读取"
    );
    assert_eq!(view.query.branches, ["refs/heads/side"]);

    app.open_context_menu(MenuTarget::LogCommit(side_oid.clone()), (0.0, 0.0));
    assert!(
        menu_commands(&app).contains(&(MenuCommand::LogCherryPick, true)),
        "筛选其他分支时提交应可单条拣选"
    );
    app.run_menu_command(MenuCommand::LogCherryPick);

    let main_after = git_stdout(&root, &["rev-parse", "HEAD"]);
    assert_ne!(main_after, main_before, "拣选应推进目标分支 HEAD");
    assert_eq!(
        git_stdout(&root, &["log", "-1", "--format=%s", "main"]),
        "side change"
    );
    assert_eq!(
        git_stdout(&root, &["rev-parse", "refs/heads/side"]),
        side_oid,
        "源分支不应移动"
    );
    assert_eq!(
        git_stdout(&root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "main"
    );
    let view = app.log_view().unwrap();
    assert_eq!(view.query.branches, ["refs/heads/side"]);
    assert!(
        view.commits.iter().any(|c| c.subject == "side change"),
        "成功后提交树应刷新并保留筛选"
    );
    assert_eq!(
        app.git.status.as_ref().and_then(|s| s.oid.as_deref()),
        Some(main_after.as_str())
    );

    // 另选一条尚未应用到 main 的提交：若分支/HEAD 核验缺失，它会被真正拣选进来，而不是因
    // 重复应用同一提交得到空补丁错误而误判测试通过。
    git_in(&root, &["switch", "-q", "side"]);
    std::fs::write(root.join("side2.txt"), "side second\n").unwrap();
    git_in(&root, &["add", "side2.txt"]);
    git_in(&root, &["commit", "-q", "-m", "side second"]);
    let unpicked = git_stdout(&root, &["rev-parse", "HEAD"]);
    git_in(&root, &["switch", "-q", "main"]);

    // 确认后 HEAD 已经移动：写入前核验最新值，拒绝并保留原样。
    let stale_head = main_after.clone();
    std::fs::write(root.join("moved.txt"), "moved\n").unwrap();
    git_in(&root, &["add", "moved.txt"]);
    git_in(&root, &["commit", "-q", "-m", "main moved"]);
    let moved = git_stdout(&root, &["rev-parse", "HEAD"]);
    app.notices.clear();
    app.run_log_confirmed(LogConfirmed::CherryPick {
        root: root.clone(),
        oid: unpicked.clone(),
        branch: "main".to_owned(),
        head: stale_head,
        merge: false,
    });
    assert_eq!(
        git_stdout(&root, &["rev-parse", "HEAD"]),
        moved,
        "HEAD 变化时应拒绝写入"
    );
    assert_eq!(
        git_stdout(&root, &["log", "-1", "--format=%s", "main"]),
        "main moved"
    );
    let said = app.notices.text().map(str::to_owned).unwrap_or_default();
    let moved_hint = winc_i18n::t!("git-log-cherry-pick-moved");
    assert!(
        said.contains(moved_hint),
        "应说明目标分支或 HEAD 已变化：{said}"
    );

    // 确认后分支已切换（HEAD 提交号不变）：同样拒绝。
    git_in(&root, &["switch", "-q", "-c", "other"]);
    app.notices.clear();
    app.run_log_confirmed(LogConfirmed::CherryPick {
        root: root.clone(),
        oid: unpicked,
        branch: "main".to_owned(),
        head: moved.clone(),
        merge: false,
    });
    assert_eq!(
        git_stdout(&root, &["rev-parse", "HEAD"]),
        moved,
        "分支变化时应拒绝写入"
    );
    assert_eq!(
        git_stdout(&root, &["log", "-1", "--format=%s", "other"]),
        "main moved"
    );
    assert_eq!(git_stdout(&root, &["rev-parse", "refs/heads/main"]), moved);
    let said = app.notices.text().map(str::to_owned).unwrap_or_default();
    assert!(
        said.contains(moved_hint),
        "应说明目标分支或 HEAD 已变化：{said}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 分离 HEAD、正在进行的其他操作和读不出的状态在拣选前被拒绝并给出本地化原因。
#[test]
fn single_cherry_pick_rejects_detached_and_in_progress_states() {
    let Some((mut app, root)) = git_app("git-log-cherry-states", false) else {
        return;
    };
    git_in(&root, &["switch", "-q", "-c", "side"]);
    std::fs::write(root.join("side.txt"), "side\n").unwrap();
    git_in(&root, &["add", "side.txt"]);
    git_in(&root, &["commit", "-q", "-m", "side change"]);
    let side_oid = git_stdout(&root, &["rev-parse", "HEAD"]);
    git_in(&root, &["switch", "-q", "main"]);

    // 分离 HEAD。
    git_in(&root, &["switch", "-q", "--detach"]);
    let detached = git_stdout(&root, &["rev-parse", "HEAD"]);
    app.git_refresh();
    app.notices.clear();
    app.request_log_cherry_pick(root.clone(), side_oid.clone());
    let said = app.notices.text().map(str::to_owned).unwrap_or_default();
    let detached_hint = winc_i18n::t!("git-log-cherry-pick-detached");
    assert!(said.contains(detached_hint), "分离 HEAD 应被拒绝：{said}");
    assert_eq!(git_stdout(&root, &["rev-parse", "HEAD"]), detached);

    // 回来以后制造一个进行中的合并（冲突停下来）。
    git_in(&root, &["switch", "-q", "main"]);
    std::fs::write(root.join("side.txt"), "main\n").unwrap();
    git_in(&root, &["add", "side.txt"]);
    git_in(&root, &["commit", "-q", "-m", "main edit"]);
    let out = Command::new(git_program())
        .arg("-C")
        .arg(&root)
        .args(["merge", "-q", "--no-commit", "--no-ff", "side"])
        .output()
        .unwrap();
    assert!(!out.status.success(), "合并应冲突并停下");
    let head = git_stdout(&root, &["rev-parse", "HEAD"]);
    app.notices.clear();
    app.request_log_cherry_pick(root.clone(), side_oid);
    let said = app.notices.text().map(str::to_owned).unwrap_or_default();
    let busy_hint = winc_i18n::t!(
        "git-log-cherry-pick-operation",
        operation = winc_editor::git::Operation::Merge.label()
    );
    assert!(
        said.contains(busy_hint.as_str()),
        "合并进行中应被拒绝：{said}"
    );
    assert_eq!(git_stdout(&root, &["rev-parse", "HEAD"]), head);
    let _ = std::fs::remove_dir_all(&root);
}

/// 拣选冲突时显示 Git 错误并保留拣选状态，可以再用应用内中止恢复。
#[test]
fn single_cherry_pick_conflict_keeps_state_for_abort() {
    use winc_editor::git::Operation;

    let Some((mut app, root)) = git_app("git-log-cherry-conflict", false) else {
        return;
    };
    std::fs::write(root.join("shared.txt"), "base\n").unwrap();
    git_in(&root, &["add", "shared.txt"]);
    git_in(&root, &["commit", "-q", "-m", "base shared"]);
    git_in(&root, &["switch", "-q", "-c", "side"]);
    std::fs::write(root.join("shared.txt"), "side\n").unwrap();
    git_in(&root, &["add", "shared.txt"]);
    git_in(&root, &["commit", "-q", "-m", "side edit"]);
    let side_oid = git_stdout(&root, &["rev-parse", "HEAD"]);
    git_in(&root, &["switch", "-q", "main"]);
    std::fs::write(root.join("shared.txt"), "main\n").unwrap();
    git_in(&root, &["add", "shared.txt"]);
    git_in(&root, &["commit", "-q", "-m", "main edit"]);
    let main_before = git_stdout(&root, &["rev-parse", "HEAD"]);
    let status_before = git_stdout(&root, &["status", "--porcelain"]);
    app.git_refresh();

    app.notices.clear();
    app.request_log_cherry_pick(root.clone(), side_oid);
    app.git_refresh();
    assert!(!app.notices.is_empty(), "冲突应显示 Git 的错误提示");
    assert_eq!(
        app.git.status.as_ref().and_then(|s| s.operation),
        Some(Operation::CherryPick),
        "冲突后应保留拣选状态"
    );
    assert_eq!(git_stdout(&root, &["rev-parse", "HEAD"]), main_before);
    assert!(
        git_stdout(&root, &["status", "--porcelain"])
            .lines()
            .any(|line| line.contains("shared.txt"))
    );

    app.run_branch_command(MenuCommand::GitAbort);
    app.git_refresh();
    assert_eq!(app.git.status.as_ref().and_then(|s| s.operation), None);
    assert_eq!(git_stdout(&root, &["rev-parse", "HEAD"]), main_before);
    assert_eq!(
        git_stdout(&root, &["status", "--porcelain"]),
        status_before,
        "中止后应恢复拣选前的工作区状态"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 按路径筛选会改写父提交列表：真实合并提交在列表里可能没有父提交，拣选仍按第一父提交应用。
#[test]
fn single_cherry_pick_detects_merge_commit_beyond_rewritten_parents() {
    use winc_editor::git::BranchScope;

    let Some((mut app, root)) = git_app("git-log-cherry-merge", false) else {
        return;
    };
    git_in(&root, &["switch", "-q", "-c", "side"]);
    std::fs::write(root.join("side.txt"), "side\n").unwrap();
    git_in(&root, &["add", "side.txt"]);
    git_in(&root, &["commit", "-q", "-m", "side change"]);
    git_in(&root, &["switch", "-q", "main"]);
    std::fs::write(root.join("main.txt"), "main\n").unwrap();
    git_in(&root, &["add", "main.txt"]);
    git_in(&root, &["commit", "-q", "-m", "main change"]);
    git_in(&root, &["merge", "-q", "--no-ff", "--no-commit", "side"]);
    std::fs::write(root.join("merged.txt"), "merged\n").unwrap();
    git_in(&root, &["add", "merged.txt"]);
    git_in(&root, &["commit", "-q", "-m", "merge adds file"]);
    let merge_oid = git_stdout(&root, &["rev-parse", "HEAD"]);
    let first_parent = git_stdout(&root, &["rev-parse", "HEAD^1"]);
    git_in(&root, &["switch", "-q", "-c", "target", &first_parent]);

    app.git_refresh();
    assert!(show_all_log(&mut app));
    app.change_log_query(|q| {
        q.branch_scope = BranchScope::All;
        q.paths = vec!["merged.txt".to_owned()];
    });
    paint(&mut app);
    let view = app.log_view().unwrap();
    let commit = view
        .commits
        .iter()
        .find(|c| c.oid == merge_oid)
        .expect("路径筛选应列出该合并提交");
    assert!(
        commit.parents.is_empty(),
        "按路径筛选后列表上的父提交应被改写为空：{:?}",
        commit.parents
    );

    app.open_context_menu(MenuTarget::LogCommit(merge_oid), (0.0, 0.0));
    assert!(
        menu_commands(&app).contains(&(MenuCommand::LogCherryPick, true)),
        "合并提交应可单条拣选"
    );
    app.run_menu_command(MenuCommand::LogCherryPick);

    assert_eq!(
        git_stdout(&root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "target"
    );
    assert_eq!(
        git_stdout(&root, &["log", "-1", "--format=%s", "target"]),
        "merge adds file"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("merged.txt")).unwrap(),
        "merged\n"
    );
    assert_eq!(
        app.log_view().unwrap().query.paths,
        ["merged.txt"],
        "成功后应保留路径筛选"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 换到另一个同样检出 main 的仓库后，先前准备结果、确认事件和直接执行入口都不能再改动旧仓库。
#[test]
fn single_cherry_pick_ignores_late_results_after_switching_repositories() {
    use crate::app::git::log::LogConfirmed;

    let Some((mut app, root_a)) = git_app("git-log-cherry-switch-a", false) else {
        return;
    };
    git_in(&root_a, &["switch", "-q", "-c", "side"]);
    std::fs::write(root_a.join("pick-a.txt"), "pick a\n").unwrap();
    git_in(&root_a, &["add", "pick-a.txt"]);
    git_in(&root_a, &["commit", "-q", "-m", "pick into a"]);
    let oid_a = git_stdout(&root_a, &["rev-parse", "HEAD"]);
    git_in(&root_a, &["switch", "-q", "main"]);
    let head_a = git_stdout(&root_a, &["rev-parse", "HEAD"]);
    assert_eq!(
        git_stdout(&root_a, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "main"
    );

    let dir_b = search_folder("git-log-cherry-switch-b");
    assert!(build_repo(&dir_b), "应能建立第二个测试仓库");
    let root_b = std::fs::canonicalize(&dir_b).unwrap_or(dir_b);
    let head_b = git_stdout(&root_b, &["rev-parse", "HEAD"]);
    assert_eq!(
        git_stdout(&root_b, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "main"
    );

    // 已切到 B：迟到的 A 准备结果、确认事件和直接执行都不得写入 A，也不改 B。
    app.git_set_root(Some(root_b.clone()));
    app.git_refresh();
    app.notices.clear();
    app.request_log_cherry_pick(root_a.clone(), oid_a.clone());
    assert_eq!(git_stdout(&root_a, &["rev-parse", "HEAD"]), head_a);
    assert_eq!(git_stdout(&root_b, &["rev-parse", "HEAD"]), head_b);

    let op = LogConfirmed::CherryPick {
        root: root_a.clone(),
        oid: oid_a,
        branch: "main".to_owned(),
        head: head_a.clone(),
        merge: false,
    };
    app.handle_event(UserEvent::GitLogConfirmed(root_a.clone(), op.clone()));
    assert_eq!(git_stdout(&root_a, &["rev-parse", "HEAD"]), head_a);
    assert_eq!(git_stdout(&root_b, &["rev-parse", "HEAD"]), head_b);

    app.run_log_confirmed(op);
    assert_eq!(git_stdout(&root_a, &["rev-parse", "HEAD"]), head_a);
    assert_eq!(git_stdout(&root_b, &["rev-parse", "HEAD"]), head_b);
    let _ = std::fs::remove_dir_all(&root_b);
    let _ = std::fs::remove_dir_all(&root_a);
}

/// linked worktree 自己 Git 目录中的 sequencer 状态用于拒绝该工作树的新拣选，且不误伤其他工作树。
#[test]
fn single_cherry_pick_rejects_linked_worktree_sequencer_without_pick_head() {
    let Some((mut app, root)) = git_app("git-log-cherry-sequencer", false) else {
        return;
    };
    git_in(&root, &["switch", "-q", "-c", "side"]);
    std::fs::write(root.join("seq-pick.txt"), "pick\n").unwrap();
    git_in(&root, &["add", "seq-pick.txt"]);
    git_in(&root, &["commit", "-q", "-m", "side pick"]);
    let oid = git_stdout(&root, &["rev-parse", "HEAD"]);
    git_in(&root, &["switch", "-q", "main"]);
    let main_before = git_stdout(&root, &["rev-parse", "HEAD"]);

    let linked = root.with_file_name("git-log-cherry-sequencer-linked");
    let _ = std::fs::remove_dir_all(&linked);
    git_in(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked-branch",
            linked.to_str().unwrap(),
            "HEAD",
        ],
    );
    let linked = std::fs::canonicalize(&linked).unwrap_or(linked);
    let linked_before = git_stdout(&linked, &["rev-parse", "HEAD"]);
    let gitdir = PathBuf::from(git_stdout(&linked, &["rev-parse", "--absolute-git-dir"]));
    let sequencer = gitdir.join("sequencer");
    std::fs::create_dir_all(&sequencer).unwrap();
    std::fs::write(sequencer.join("todo"), format!("pick {oid}\n")).unwrap();
    assert!(!gitdir.join("CHERRY_PICK_HEAD").exists());
    assert!(!gitdir.join("REVERT_HEAD").exists());

    app.git_set_root(Some(linked.clone()));
    app.git_refresh();
    app.notices.clear();
    app.request_log_cherry_pick(linked.clone(), oid.clone());
    let said = app.notices.text().map(str::to_owned).unwrap_or_default();
    let busy_hint = winc_i18n::t!(
        "git-log-cherry-pick-operation",
        operation = winc_editor::git::Operation::CherryPick.label()
    );
    assert!(
        said.contains(busy_hint.as_str()),
        "linked worktree 的 sequencer 应拒绝拣选：{said}"
    );
    assert_eq!(git_stdout(&linked, &["rev-parse", "HEAD"]), linked_before);
    assert_eq!(git_stdout(&root, &["rev-parse", "HEAD"]), main_before);

    // 同一仓库的主工作树没有 sequencer：仍可正常拣选，linked worktree 也不受影响。
    app.git_set_root(Some(root.clone()));
    app.git_refresh();
    app.notices.clear();
    app.request_log_cherry_pick(root.clone(), oid);
    let main_after = git_stdout(&root, &["rev-parse", "HEAD"]);
    assert_ne!(main_after, main_before);
    assert_eq!(
        git_stdout(&root, &["log", "-1", "--format=%s", "main"]),
        "side pick"
    );
    assert_eq!(git_stdout(&linked, &["rev-parse", "HEAD"]), linked_before);
    assert!(sequencer.is_dir());
    let _ = std::fs::remove_dir_all(&linked);
    let _ = std::fs::remove_dir_all(&root);
}
