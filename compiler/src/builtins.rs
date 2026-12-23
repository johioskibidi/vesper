//! Built-in standard library lowering for the Vesper compiler.

use crate::ast::*;
use crate::codegen::{bind_names, Codegen, CompileError, FnCtx};
use crate::types::Ty;

impl Codegen {
    fn callback_ptr(&mut self, ctx: &mut FnCtx, expr: &Expr, params: &[Ty], ret: &Ty, line: usize, must_be_void: bool) -> Result<String, CompileError> {
        let (cname, fty) = self.compile_callback(ctx, expr, params, ret, line)?;
        if let Ty::Fn(_, actual_ret) = &fty {
            if must_be_void && **actual_ret != Ty::Void {
                return Err(CompileError::new(line, format!("this callback must not return a value (found {})", actual_ret.display())));
            }
            if !must_be_void && *ret != Ty::Void && **actual_ret != *ret {
                return Err(CompileError::new(line, format!("callback must return {}, found {}", ret.display(), actual_ret.display())));
            }
        }
        Ok(format!("(void*){}", cname))
    }

    fn expect_void_args(&self, name: &str, args: &[CallArg], line: usize) -> Result<(), CompileError> {
        if !args.is_empty() {
            return Err(CompileError::new(line, format!("{}() takes no arguments", name)));
        }
        Ok(())
    }

    pub(crate) fn compile_builtin(&mut self, ctx: &mut FnCtx, out: &mut String, name: &str, args: &[CallArg], line: usize) -> Result<(String, Ty), CompileError> {
        let slots = |names: &[&str], args: &[CallArg], line: usize| bind_names(names, args, line);
        match name {
            // ---------- console / process ----------
            "print" | "println" | "say" => {
                let s = slots(&["value"], args, line)?;
                let (v, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "value")?;
                Ok((self.print_call(&v, &t, line)?, Ty::Void))
            }
            "assert" => {
                let s = slots(&["condition", "message"], args, line)?;
                let (cond, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Bool), line, "condition")?;
                let (msg, _) = self.eval_arg(ctx, out, &s[1], Some(Expr::Str("assertion failed".into())), Some(&Ty::Str), line, "message")?;
                Ok((format!("(({}) ? (void)0 : (vsp_eprint_s({}), vsp_exit(1), (void)0))", cond, msg), Ty::Void))
            }
            "input" | "readline" => {
                let s = slots(&["prompt"], args, line)?;
                let (p, _) = self.eval_arg(ctx, out, &s[0], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "prompt")?;
                Ok((format!("vsp_readline({})", p), Ty::Str))
            }
            "exit" => {
                let s = slots(&["code"], args, line)?;
                let (c, _) = self.eval_arg(ctx, out, &s[0], Some(Expr::Int(0)), Some(&Ty::Int), line, "code")?;
                Ok((format!("vsp_exit({})", c), Ty::Void))
            }
            "sleep" => {
                let s = slots(&["milliseconds"], args, line)?;
                let (c, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "milliseconds")?;
                Ok((format!("vsp_sleep_ms({})", c), Ty::Void))
            }
            "time" => { self.expect_void_args(name, args, line)?; Ok(("vsp_time()".into(), Ty::Float)) }
            "clock" => { self.expect_void_args(name, args, line)?; Ok(("vsp_clock_ms()".into(), Ty::Int)) }
            "random" => { self.expect_void_args(name, args, line)?; Ok(("vsp_random()".into(), Ty::Float)) }
            "randomint" => {
                let s = slots(&["min", "max"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "min")?;
                let (b, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "max")?;
                Ok((format!("vsp_randomint({}, {})", a, b), Ty::Int))
            }
            "appdir" => { self.expect_void_args(name, args, line)?; Ok(("vsp_appdir()".into(), Ty::Str)) }
            "cwd" => { self.expect_void_args(name, args, line)?; Ok(("vsp_cwd()".into(), Ty::Str)) }
            "env" => {
                let s = slots(&["name"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "name")?;
                Ok((format!("vsp_env({})", a), Ty::Str))
            }
            "argcount" => { self.expect_void_args(name, args, line)?; Ok(("vsp_argc()".into(), Ty::Int)) }
            "arg" => {
                let s = slots(&["index"], args, line)?;
                let (i, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "index")?;
                Ok((format!("vsp_argv({})", i), Ty::Str))
            }
            "openurl" => {
                let s = slots(&["url"], args, line)?;
                let (u, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "url")?;
                Ok((format!("vsp_openurl({})", u), Ty::Bool))
            }
            "shell" => {
                let s = slots(&["command"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "command")?;
                Ok((format!("vsp_shell({})", a), Ty::Int))
            }
            "shelloutput" => {
                let s = slots(&["command"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "command")?;
                Ok((format!("vsp_shelloutput({})", a), Ty::Str))
            }

            // ---------- files / HTTP / media ----------
            "readfile" | "httpget" => {
                let s = slots(&["path"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "path")?;
                let f = if name == "readfile" { "vsp_readfile" } else { "vsp_httpget" };
                Ok((format!("{}({})", f, a), Ty::Str))
            }
            "writefile" | "appendfile" => {
                let s = slots(&["path", "data"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "path")?;
                let (b, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "data")?;
                let f = if name == "writefile" { "vsp_writefile" } else { "vsp_appendfile" };
                Ok((format!("{}({}, {})", f, a, b), Ty::Bool))
            }
            "fileexists" | "deletefile" => {
                let s = slots(&["path"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "path")?;
                let f = if name == "fileexists" { "vsp_fileexists" } else { "vsp_deletefile" };
                Ok((format!("{}({})", f, a), Ty::Bool))
            }
            "downloadfile" => {
                let s = slots(&["url", "savepath"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "url")?;
                let (b, _) = self.eval_arg(ctx, out, &s[1], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "savepath")?;
                Ok((format!("vsp_downloadfile({}, {})", a, b), Ty::Str))
            }
            "httppost" => {
                let s = slots(&["url", "body", "content_type"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "url")?;
                let (b, _) = self.eval_arg(ctx, out, &s[1], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "body")?;
                let (c, _) = self.eval_arg(ctx, out, &s[2], Some(Expr::Str("application/json".into())), Some(&Ty::Str), line, "content_type")?;
                Ok((format!("vsp_httppost({}, {}, {})", a, b, c), Ty::Str))
            }
            "httprequest" => {
                let s = slots(&["method", "url", "headers", "body"], args, line)?;
                let (m, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "method")?;
                let (u, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "url")?;
                let (h, _) = self.eval_arg(ctx, out, &s[2], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "headers")?;
                let (b, _) = self.eval_arg(ctx, out, &s[3], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "body")?;
                Ok((format!("vsp_http_request({}, {}, {}, {})", m, u, h, b), Ty::Str))
            }
            "playvideo" | "playaudio" | "playimage" => {
                let s = slots(&["source"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "source")?;
                let k = match name { "playvideo" => 0, "playaudio" => 1, _ => 2 };
                Ok((format!("vsp_playmedia({}, {})", a, k), Ty::Bool))
            }

            // ---------- UI ----------
            "window" => {
                let s = slots(&["title", "width", "height"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "title")?;
                let (w, _) = self.eval_arg(ctx, out, &s[1], Some(Expr::Int(1000)), Some(&Ty::Int), line, "width")?;
                let (h, _) = self.eval_arg(ctx, out, &s[2], Some(Expr::Int(700)), Some(&Ty::Int), line, "height")?;
                Ok((format!("vsp_ui_window({}, {}, {})", t, w, h), Ty::Widget))
            }
            "frame" => {
                let s = slots(&["x", "y", "width", "height", "color"], args, line)?;
                let (x, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "y")?;
                let (w, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Int), line, "width")?;
                let (h, _) = self.eval_arg(ctx, out, &s[3], None, Some(&Ty::Int), line, "height")?;
                let (c, _) = self.eval_arg(ctx, out, &s[4], Some(Expr::Str("#1e293b".into())), Some(&Ty::Str), line, "color")?;
                Ok((format!("vsp_ui_frame({}, {}, {}, {}, {})", x, y, w, h, c), Ty::Widget))
            }
            "label" => {
                let s = slots(&["text", "x", "y", "size", "color", "width", "height"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (x, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Int), line, "y")?;
                let (sz, _) = self.eval_arg(ctx, out, &s[3], Some(Expr::Int(18)), Some(&Ty::Int), line, "size")?;
                let (c, _) = self.eval_arg(ctx, out, &s[4], Some(Expr::Str("#f8fafc".into())), Some(&Ty::Str), line, "color")?;
                let (w, _) = self.eval_arg(ctx, out, &s[5], Some(Expr::Int(0)), Some(&Ty::Int), line, "width")?;
                let (h, _) = self.eval_arg(ctx, out, &s[6], Some(Expr::Int(0)), Some(&Ty::Int), line, "height")?;
                Ok((format!("vsp_ui_label({}, {}, {}, {}, {}, {}, {})", t, x, y, sz, c, w, h), Ty::Widget))
            }
            "button" => {
                let s = slots(&["text", "x", "y", "width", "height", "callback", "color", "textcolor"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (x, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Int), line, "y")?;
                let (w, _) = self.eval_arg(ctx, out, &s[3], Some(Expr::Int(180)), Some(&Ty::Int), line, "width")?;
                let (h, _) = self.eval_arg(ctx, out, &s[4], Some(Expr::Int(44)), Some(&Ty::Int), line, "height")?;
                let cb = match s[5].as_ref().map(|a| a.value.clone()) {
                    None | Some(Expr::Null) => "NULL".to_string(),
                    Some(e) => self.callback_ptr(ctx, &e, &[], &Ty::Void, line, true)?,
                };
                let (c, _) = self.eval_arg(ctx, out, &s[6], Some(Expr::Str("#10b981".into())), Some(&Ty::Str), line, "color")?;
                let (tc, _) = self.eval_arg(ctx, out, &s[7], Some(Expr::Str("#04130d".into())), Some(&Ty::Str), line, "textcolor")?;
                Ok((format!("vsp_ui_button({}, {}, {}, {}, {}, {}, {}, {})", t, x, y, w, h, cb, c, tc), Ty::Widget))
            }
            "inputbox" => {
                let s = slots(&["placeholder", "x", "y", "width", "height", "value"], args, line)?;
                let (p, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "placeholder")?;
                let (x, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Int), line, "y")?;
                let (w, _) = self.eval_arg(ctx, out, &s[3], Some(Expr::Int(260)), Some(&Ty::Int), line, "width")?;
                let (h, _) = self.eval_arg(ctx, out, &s[4], Some(Expr::Int(42)), Some(&Ty::Int), line, "height")?;
                let (v, _) = self.eval_arg(ctx, out, &s[5], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "value")?;
                Ok((format!("vsp_ui_input({}, {}, {}, {}, {}, {})", p, x, y, w, h, v), Ty::Widget))
            }
            "textbox" => {
                let s = slots(&["text", "x", "y", "width", "height", "readonly"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (x, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Int), line, "y")?;
                let (w, _) = self.eval_arg(ctx, out, &s[3], None, Some(&Ty::Int), line, "width")?;
                let (h, _) = self.eval_arg(ctx, out, &s[4], None, Some(&Ty::Int), line, "height")?;
                let (ro, _) = self.eval_arg(ctx, out, &s[5], Some(Expr::Bool(true)), Some(&Ty::Bool), line, "readonly")?;
                Ok((format!("vsp_ui_textbox({}, {}, {}, {}, {}, {})", t, x, y, w, h, ro), Ty::Widget))
            }
            "begincolumn" => {
                let s = slots(&["x", "y", "width", "itemheight", "gap"], args, line)?;
                let (x, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "y")?;
                let (w, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Int), line, "width")?;
                let (ih, _) = self.eval_arg(ctx, out, &s[3], None, Some(&Ty::Int), line, "itemheight")?;
                let (g, _) = self.eval_arg(ctx, out, &s[4], Some(Expr::Int(10)), Some(&Ty::Int), line, "gap")?;
                Ok((format!("vsp_ui_begin_column({}, {}, {}, {}, {})", x, y, w, ih, g), Ty::Void))
            }
            "beginrow" => {
                let s = slots(&["x", "y", "itemwidth", "itemheight", "gap"], args, line)?;
                let (x, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "y")?;
                let (w, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Int), line, "itemwidth")?;
                let (ih, _) = self.eval_arg(ctx, out, &s[3], None, Some(&Ty::Int), line, "itemheight")?;
                let (g, _) = self.eval_arg(ctx, out, &s[4], Some(Expr::Int(10)), Some(&Ty::Int), line, "gap")?;
                Ok((format!("vsp_ui_begin_row({}, {}, {}, {}, {})", x, y, w, ih, g), Ty::Void))
            }
            "endlayout" => { self.expect_void_args(name, args, line)?; Ok(("vsp_ui_end_layout()".into(), Ty::Void)) }
            "onclick" => {
                let s = slots(&["widget", "callback"], args, line)?;
                let (w, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Widget), line, "widget")?;
                let cbexpr = s[1].as_ref().ok_or_else(|| CompileError::new(line, "onclick needs a callback"))?.value.clone();
                let cb = self.callback_ptr(ctx, &cbexpr, &[], &Ty::Void, line, true)?;
                Ok((format!("vsp_ui_onclick({}, {})", w, cb), Ty::Void))
            }
            "inputvalue" | "gettext" => {
                let s = slots(&["widget"], args, line)?;
                let (w, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Widget), line, "widget")?;
                Ok((format!("vsp_ui_inputvalue({})", w), Ty::Str))
            }
            "settext" => {
                let s = slots(&["widget", "text"], args, line)?;
                let (w, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Widget), line, "widget")?;
                let (t, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "text")?;
                Ok((format!("vsp_ui_settext({}, {})", w, t), Ty::Void))
            }
            "setcolor" => {
                let s = slots(&["widget", "color"], args, line)?;
                let (w, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Widget), line, "widget")?;
                let (c, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "color")?;
                Ok((format!("vsp_ui_setcolor({}, {})", w, c), Ty::Void))
            }
            "show" | "hide" => {
                let s = slots(&["widget"], args, line)?;
                let (w, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Widget), line, "widget")?;
                Ok((format!("vsp_ui_show({}, {})", w, name == "show"), Ty::Void))
            }
            "settitle" => {
                let s = slots(&["title"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "title")?;
                Ok((format!("vsp_ui_settitle({})", t), Ty::Void))
            }
            "closewindow" => { self.expect_void_args(name, args, line)?; Ok(("vsp_ui_close()".into(), Ty::Void)) }
            "fullscreentoggle" => {
                let s = slots(&["key", "enabled"], args, line)?;
                let kexpr = s[0].as_ref().ok_or_else(|| CompileError::new(line, "fullscreentoggle needs a key, e.g. f11"))?.value.clone();
                let key = self.compile_key_expr(&kexpr, line)?;
                let (on, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Bool), line, "enabled")?;
                Ok((format!("vsp_set_fullscreen_key({}, {})", key, on), Ty::Void))
            }

            // ---------- game canvas ----------
            "gfx_loop" => {
                let s = slots(&["update"], args, line)?;
                let cbexpr = s[0].as_ref().ok_or_else(|| CompileError::new(line, "gfx_loop needs an update callback, e.g. gfx_loop(fn(dt) { ... })"))?.value.clone();
                let cb = self.callback_ptr(ctx, &cbexpr, &[Ty::Float], &Ty::Void, line, true)?;
                Ok((format!("vsp_gfx_loop({})", cb), Ty::Void))
            }
            "gfx_clear" => {
                let s = slots(&["color"], args, line)?;
                let (c, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "color")?;
                Ok((format!("vsp_gfx_clear({})", c), Ty::Void))
            }
            "gfx_rect" => {
                let s = slots(&["x", "y", "width", "height", "color"], args, line)?;
                let (x, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Float), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Float), line, "y")?;
                let (w, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Float), line, "width")?;
                let (h, _) = self.eval_arg(ctx, out, &s[3], None, Some(&Ty::Float), line, "height")?;
                let (c, _) = self.eval_arg(ctx, out, &s[4], None, Some(&Ty::Str), line, "color")?;
                Ok((format!("vsp_gfx_rect({}, {}, {}, {}, {})", x, y, w, h, c), Ty::Void))
            }
            "gfx_circle" => {
                let s = slots(&["x", "y", "radius", "color"], args, line)?;
                let (x, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Float), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Float), line, "y")?;
                let (r, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Float), line, "radius")?;
                let (c, _) = self.eval_arg(ctx, out, &s[3], None, Some(&Ty::Str), line, "color")?;
                Ok((format!("vsp_gfx_circle({}, {}, {}, {})", x, y, r, c), Ty::Void))
            }
            "gfx_line" => {
                let s = slots(&["x1", "y1", "x2", "y2", "width", "color"], args, line)?;
                let (x1, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Float), line, "x1")?;
                let (y1, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Float), line, "y1")?;
                let (x2, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Float), line, "x2")?;
                let (y2, _) = self.eval_arg(ctx, out, &s[3], None, Some(&Ty::Float), line, "y2")?;
                let (w, _) = self.eval_arg(ctx, out, &s[4], Some(Expr::Float(2.0)), Some(&Ty::Float), line, "width")?;
                let (c, _) = self.eval_arg(ctx, out, &s[5], None, Some(&Ty::Str), line, "color")?;
                Ok((format!("vsp_gfx_line({}, {}, {}, {}, {}, {})", x1, y1, x2, y2, w, c), Ty::Void))
            }
            "gfx_poly" => {
                let s = slots(&["x1", "y1", "x2", "y2", "x3", "y3", "color"], args, line)?;
                let mut vals = vec![];
                for (i, pn) in ["x1", "y1", "x2", "y2", "x3", "y3"].iter().enumerate() {
                    let (v, _) = self.eval_arg(ctx, out, &s[i], None, Some(&Ty::Float), line, pn)?;
                    vals.push(v);
                }
                let (c, _) = self.eval_arg(ctx, out, &s[6], None, Some(&Ty::Str), line, "color")?;
                Ok((format!("vsp_gfx_poly({}, {}, {}, {}, {}, {}, {})", vals[0], vals[1], vals[2], vals[3], vals[4], vals[5], c), Ty::Void))
            }
            "gfx_text" => {
                let s = slots(&["text", "x", "y", "size", "color"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (x, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Float), line, "x")?;
                let (y, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Float), line, "y")?;
                let (sz, _) = self.eval_arg(ctx, out, &s[3], Some(Expr::Float(18.0)), Some(&Ty::Float), line, "size")?;
                let (c, _) = self.eval_arg(ctx, out, &s[4], Some(Expr::Str("#ffffff".into())), Some(&Ty::Str), line, "color")?;
                Ok((format!("vsp_gfx_text({}, {}, {}, {}, {})", t, x, y, sz, c), Ty::Void))
            }
            "gfx_key" => {
                let s = slots(&["key"], args, line)?;
                let kexpr = s[0].as_ref().ok_or_else(|| CompileError::new(line, "gfx_key needs a key, e.g. gfx_key(w)"))?.value.clone();
                let key = self.compile_key_expr(&kexpr, line)?;
                Ok((format!("vsp_gfx_key({})", key), Ty::Bool))
            }
            "gfx_mousex" => { self.expect_void_args(name, args, line)?; Ok(("vsp_gfx_mouse_x()".into(), Ty::Float)) }
            "gfx_mousey" => { self.expect_void_args(name, args, line)?; Ok(("vsp_gfx_mouse_y()".into(), Ty::Float)) }
            "gfx_mousedown" => { self.expect_void_args(name, args, line)?; Ok(("vsp_gfx_mouse_down()".into(), Ty::Bool)) }
            "gfxwidth" => { self.expect_void_args(name, args, line)?; Ok(("vsp_gfx_width()".into(), Ty::Int)) }
            "gfxheight" => { self.expect_void_args(name, args, line)?; Ok(("vsp_gfx_height()".into(), Ty::Int)) }
            "gfx_settitle" => {
                let s = slots(&["title"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "title")?;
                Ok((format!("vsp_gfx_set_title({})", t), Ty::Void))
            }
            "gfx_quit" => { self.expect_void_args(name, args, line)?; Ok(("vsp_gfx_quit()".into(), Ty::Void)) }

            // ---------- LAN ----------
            "openlan" => {
                let s = slots(&["port"], args, line)?;
                let (p, _) = self.eval_arg(ctx, out, &s[0], Some(Expr::Int(7777)), Some(&Ty::Int), line, "port")?;
                Ok((format!("vsp_lan_open({})", p), Ty::Bool))
            }
            "joinlan" => {
                let s = slots(&["host", "port"], args, line)?;
                let (h, _) = self.eval_arg(ctx, out, &s[0], Some(Expr::Str("127.0.0.1".into())), Some(&Ty::Str), line, "host")?;
                let (p, _) = self.eval_arg(ctx, out, &s[1], Some(Expr::Int(7777)), Some(&Ty::Int), line, "port")?;
                Ok((format!("vsp_lan_join({}, {})", h, p), Ty::Bool))
            }
            "lansend" => {
                let s = slots(&["message"], args, line)?;
                let (m, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "message")?;
                Ok((format!("vsp_lan_send({})", m), Ty::Int))
            }
            "lanrecv" => { self.expect_void_args(name, args, line)?; Ok(("vsp_lan_recv()".into(), Ty::Str)) }
            "lanclients" => { self.expect_void_args(name, args, line)?; Ok(("vsp_lan_clients()".into(), Ty::Int)) }
            "lanclose" => { self.expect_void_args(name, args, line)?; Ok(("vsp_lan_close()".into(), Ty::Void)) }

            // ---------- crypto ----------
            "sha256" | "sha512" | "base64encode" | "base64decode" | "jsonescape" | "upper" | "lower" | "trim" | "urlencode" | "striptags" => {
                let s = slots(&["text"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let f = match name {
                    "sha256" => "vsp_sha256", "sha512" => "vsp_sha512", "base64encode" => "vsp_base64_encode",
                    "base64decode" => "vsp_base64_decode", "jsonescape" => "vsp_json_escape", "upper" => "vsp_upper",
                    "lower" => "vsp_lower", "trim" => "vsp_trim", "urlencode" => "vsp_urlencode", _ => "vsp_striptags",
                };
                Ok((format!("{}({})", f, a), Ty::Str))
            }
            "hmacsha256" => {
                let s = slots(&["key", "text"], args, line)?;
                let (k, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "key")?;
                let (t, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "text")?;
                Ok((format!("vsp_hmac_sha256({}, {})", k, t), Ty::Str))
            }
            "pbkdf2" => {
                let s = slots(&["password", "salt", "iterations"], args, line)?;
                let (p, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "password")?;
                let (sa, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "salt")?;
                let (it, _) = self.eval_arg(ctx, out, &s[2], Some(Expr::Int(100000)), Some(&Ty::Int), line, "iterations")?;
                Ok((format!("vsp_pbkdf2({}, {}, {})", p, sa, it), Ty::Str))
            }
            "randomhex" => {
                let s = slots(&["bytes"], args, line)?;
                let (b, _) = self.eval_arg(ctx, out, &s[0], Some(Expr::Int(16)), Some(&Ty::Int), line, "bytes")?;
                Ok((format!("vsp_randomhex({})", b), Ty::Str))
            }
            "uuid" => { self.expect_void_args(name, args, line)?; Ok(("vsp_uuid()".into(), Ty::Str)) }
            "hex" | "bin" => {
                let s = slots(&["value"], args, line)?;
                let (v, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "value")?;
                let f = if name == "hex" { "vsp_hex" } else { "vsp_bin" };
                Ok((format!("{}({})", f, v), Ty::Str))
            }

            // ---------- conversions / strings / lists ----------
            "len" | "length" => {
                let s = slots(&["value"], args, line)?;
                let (v, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "value")?;
                match t {
                    Ty::Str => Ok((format!("vsp_strlen({})", v), Ty::Int)),
                    Ty::List(elem) => {
                        self.ensure_list_type(&Ty::List(elem.clone()));
                        Ok((format!("{}({})", self.list_fn(&elem, "len"), v), Ty::Int))
                    }
                    Ty::Array(_, n) => Ok((format!("((int64_t){})", n), Ty::Int)),
                    other => Err(CompileError::new(line, format!("len() does not work on {}", other.display()))),
                }
            }
            "str" | "string" => {
                let s = slots(&["value"], args, line)?;
                let (v, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "value")?;
                Ok((self.as_string(&v, &t, line)?, Ty::Str))
            }
            "int" => {
                let s = slots(&["value"], args, line)?;
                let (v, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "value")?;
                let c = match t {
                    Ty::Int => v,
                    Ty::Float => format!("((int64_t)({}))", v),
                    Ty::Bool => format!("((int64_t)({}))", v),
                    Ty::Str => format!("vsp_parse_i({})", v),
                    other => return Err(CompileError::new(line, format!("int() cannot convert {}", other.display()))),
                };
                Ok((c, Ty::Int))
            }
            "float" | "number" => {
                let s = slots(&["value"], args, line)?;
                let (v, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "value")?;
                let c = match t {
                    Ty::Float => v,
                    Ty::Int | Ty::Bool => format!("((double)({}))", v),
                    Ty::Str => format!("vsp_parse_f({})", v),
                    other => return Err(CompileError::new(line, format!("float() cannot convert {}", other.display()))),
                };
                Ok((c, Ty::Float))
            }
            "bool" => {
                let s = slots(&["value"], args, line)?;
                let (v, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "value")?;
                let c = match t {
                    Ty::Bool => v,
                    Ty::Int => format!("(({}) != 0)", v),
                    Ty::Str => format!("(vsp_strlen({}) > 0)", v),
                    Ty::Ptr(_) | Ty::Class(_) | Ty::Widget => format!("(({}) != NULL)", v),
                    other => return Err(CompileError::new(line, format!("bool() cannot convert {}", other.display()))),
                };
                Ok((c, Ty::Bool))
            }
            "substr" | "substring" => {
                let s = slots(&["text", "start", "length"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (st, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "start")?;
                let (ln, _) = self.eval_arg(ctx, out, &s[2], Some(Expr::Int(-1)), Some(&Ty::Int), line, "length")?;
                Ok((format!("vsp_substr({}, {}, {})", t, st, ln), Ty::Str))
            }
            "contains" | "startswith" | "endswith" => {
                let s = slots(&["text", "part"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (p, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "part")?;
                let f = match name { "contains" => "vsp_contains", "startswith" => "vsp_startswith", _ => "vsp_endswith" };
                Ok((format!("{}({}, {})", f, t, p), Ty::Bool))
            }
            "indexof" | "find" => {
                let s = slots(&["text", "part"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (p, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "part")?;
                Ok((format!("vsp_indexof({}, {})", t, p), Ty::Int))
            }
            "urldecode" => {
                let s = slots(&["text"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                Ok((format!("vsp_urldecode({})", t), Ty::Str))
            }
            "listdir" => {
                let s = slots(&["path"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "path")?;
                Ok((format!("vsp_listdir({})", t), Ty::Str))
            }
            "replace" => {
                let s = slots(&["text", "from", "to"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (a, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "from")?;
                let (b, _) = self.eval_arg(ctx, out, &s[2], None, Some(&Ty::Str), line, "to")?;
                Ok((format!("vsp_replace({}, {}, {})", t, a, b), Ty::Str))
            }
            "split" => {
                let s = slots(&["text", "separator"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                let (a, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "separator")?;
                Ok((format!("vsp_split({}, {})", t, a), Ty::List(Box::new(Ty::Str))))
            }
            "join" => {
                let s = slots(&["list", "separator"], args, line)?;
                let (l, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "list")?;
                if t != Ty::List(Box::new(Ty::Str)) {
                    return Err(CompileError::new(line, "join() expects List<string> as its first argument"));
                }
                let (sep, _) = self.eval_arg(ctx, out, &s[1], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "separator")?;
                Ok((format!("vsp_join_str({}, {})", l, sep), Ty::Str))
            }
            "chr" => {
                let s = slots(&["code"], args, line)?;
                let (c, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "code")?;
                Ok((format!("vsp_chr({})", c), Ty::Str))
            }
            "ord" => {
                let s = slots(&["text"], args, line)?;
                let (t, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "text")?;
                Ok((format!("vsp_ord({})", t), Ty::Int))
            }

            // ---------- JSON ----------
            "jsonget" | "jsonstr" => {
                let s = slots(&["json", "path"], args, line)?;
                let (j, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "json")?;
                let (p, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "path")?;
                let f = if name == "jsonget" { "vsp_json_get" } else { "vsp_json_str" };
                Ok((format!("{}({}, {})", f, j, p), Ty::Str))
            }
            "jsonint" => {
                let s = slots(&["json", "path"], args, line)?;
                let (j, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "json")?;
                let (p, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "path")?;
                Ok((format!("vsp_json_int({}, {})", j, p), Ty::Int))
            }
            "jsonfloat" => {
                let s = slots(&["json", "path"], args, line)?;
                let (j, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "json")?;
                let (p, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "path")?;
                Ok((format!("vsp_json_float({}, {})", j, p), Ty::Float))
            }
            "jsonbool" => {
                let s = slots(&["json", "path"], args, line)?;
                let (j, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "json")?;
                let (p, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Str), line, "path")?;
                Ok((format!("vsp_json_bool({}, {})", j, p), Ty::Bool))
            }
            "jsonarraylen" => {
                let s = slots(&["json", "path"], args, line)?;
                let (j, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "json")?;
                let (p, _) = self.eval_arg(ctx, out, &s[1], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "path")?;
                Ok((format!("vsp_json_array_len({}, {})", j, p), Ty::Int))
            }
            "jsonarrayget" => {
                let s = slots(&["array", "index"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Str), line, "array")?;
                let (i, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Int), line, "index")?;
                Ok((format!("vsp_json_array_get({}, {})", a, i), Ty::Str))
            }

            // ---------- low-level / concurrency ----------
            "alloc" => {
                if ctx.unsafe_depth == 0 {
                    return Err(CompileError::new(line, "alloc() is only allowed inside an unsafe block"));
                }
                let s = slots(&["bytes"], args, line)?;
                let (b, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "bytes")?;
                Ok((format!("vsp_alloc({})", b), Ty::Ptr(Box::new(Ty::Void))))
            }
            "free" => {
                if ctx.unsafe_depth == 0 {
                    return Err(CompileError::new(line, "free() is only allowed inside an unsafe block"));
                }
                let s = slots(&["pointer"], args, line)?;
                let (p, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "pointer")?;
                if !matches!(t, Ty::Ptr(_)) {
                    return Err(CompileError::new(line, format!("free() expects a pointer, found {}", t.display())));
                }
                Ok((format!("(vsp_free({}), (void)0)", p), Ty::Void))
            }
            "mutex" => { self.expect_void_args(name, args, line)?; Ok(("vsp_mutex_new()".into(), Ty::Ptr(Box::new(Ty::Void)))) }
            "lock" | "unlock" => {
                let s = slots(&["mutex"], args, line)?;
                let (m, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "mutex")?;
                if !matches!(t, Ty::Ptr(_)) {
                    return Err(CompileError::new(line, format!("{}() expects a mutex", name)));
                }
                Ok((format!("vsp_{}({})", name, m), Ty::Void))
            }
            "httpserve" => {
                let s = slots(&["port", "handler"], args, line)?;
                let (p, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Int), line, "port")?;
                let hexpr = s[1].as_ref().ok_or_else(|| CompileError::new(line, "httpserve needs a handler such as fn(request) { return \"200 text/plain\\nHello\" }"))?.value.clone();
                let cb = self.callback_ptr(ctx, &hexpr, &[Ty::Str], &Ty::Str, line, false)?;
                Ok((format!("vsp_http_serve({}, (const char* (*)(const char*)){})", p, cb), Ty::Void))
            }

            // ---------- math ----------
            "abs" => {
                let s = slots(&["value"], args, line)?;
                let (v, t) = self.eval_arg(ctx, out, &s[0], None, None, line, "value")?;
                match t {
                    Ty::Int => Ok((format!("llabs({})", v), Ty::Int)),
                    Ty::Float => Ok((format!("fabs({})", v), Ty::Float)),
                    other => Err(CompileError::new(line, format!("abs() needs a number, found {}", other.display()))),
                }
            }
            "min" | "max" => {
                let s = slots(&["a", "b"], args, line)?;
                let (a, ta) = self.eval_arg(ctx, out, &s[0], None, None, line, "a")?;
                let (b, tb) = self.eval_arg(ctx, out, &s[1], None, None, line, "b")?;
                if !ta.is_numeric() || !tb.is_numeric() {
                    return Err(CompileError::new(line, "min/max need two numbers"));
                }
                let isf = ta == Ty::Float || tb == Ty::Float;
                let aa = if isf && ta == Ty::Int { format!("((double)({}))", a) } else { a };
                let bb = if isf && tb == Ty::Int { format!("((double)({}))", b) } else { b };
                let f = if name == "min" { "fmin" } else { "fmax" };
                if isf {
                    Ok((format!("{}({}, {})", f, aa, bb), Ty::Float))
                } else {
                    Ok((format!("((({}) > ({})) ? ({}) : ({}))", if name == "min" { bb.clone() } else { aa.clone() }, if name == "min" { aa.clone() } else { bb.clone() }, if name == "min" { aa } else { bb.clone() }, if name == "min" { bb } else { bb }), Ty::Int))
                }
            }
            "clamp" => {
                let s = slots(&["value", "low", "high"], args, line)?;
                let (v, tv) = self.eval_arg(ctx, out, &s[0], None, None, line, "value")?;
                let (lo, tl) = self.eval_arg(ctx, out, &s[1], None, None, line, "low")?;
                let (hi, th) = self.eval_arg(ctx, out, &s[2], None, None, line, "high")?;
                if !tv.is_numeric() || !tl.is_numeric() || !th.is_numeric() {
                    return Err(CompileError::new(line, "clamp() needs three numbers"));
                }
                let isf = tv == Ty::Float || tl == Ty::Float || th == Ty::Float;
                let lift = |c: String, t: &Ty| if isf && *t == Ty::Int { format!("((double)({}))", c) } else { c };
                let v = lift(v, &tv); let lo = lift(lo, &tl); let hi = lift(hi, &th);
                let c = format!("((({}) < ({}) ? ({}) : (({}) > ({}) ? ({}) : ({}))))", v, lo, lo, v, hi, hi, v);
                Ok((c, if isf { Ty::Float } else { Ty::Int }))
            }
            "sqrt" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "floor" | "ceil" | "round" | "log" | "log10" | "exp" => {
                let s = slots(&["value"], args, line)?;
                let (v, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Float), line, "value")?;
                let f = match name { "log" => "log", other => other };
                Ok((format!("{}({})", f, v), Ty::Float))
            }
            "pow" => {
                let s = slots(&["base", "exponent"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Float), line, "base")?;
                let (b, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Float), line, "exponent")?;
                Ok((format!("pow({}, {})", a, b), Ty::Float))
            }
            "atan2" => {
                let s = slots(&["y", "x"], args, line)?;
                let (a, _) = self.eval_arg(ctx, out, &s[0], None, Some(&Ty::Float), line, "y")?;
                let (b, _) = self.eval_arg(ctx, out, &s[1], None, Some(&Ty::Float), line, "x")?;
                Ok((format!("atan2({}, {})", a, b), Ty::Float))
            }
            _ => Err(CompileError::new(line, format!("undefined function '{}'", name))),
        }
    }
}
