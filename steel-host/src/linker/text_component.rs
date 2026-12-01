use text_components::{Modifier, TextComponent};
use wasmtime::component::Resource;

use crate::{
    linker::host::plugin_sdk::text_component::{
        self, ClickEvent, Color, HostTextComponent, HoverEvent,
    },
    plugin::PluginState,
};

impl From<ClickEvent> for text_components::interactivity::ClickEvent {
    fn from(value: ClickEvent) -> Self {
        match value {
            ClickEvent::OpenUrl(url) => Self::open_url(url),
            ClickEvent::RunCommand(command) => Self::run_command(command),
            ClickEvent::SuggestCommand(command) => Self::suggest_command(command),
            ClickEvent::ChangePage(page) => Self::change_page(page),
            ClickEvent::CopyToClipboard(value) => Self::copy_to_clipboard(value),
        }
    }
}

impl HoverEvent {
    pub fn into(
        self,
        state: &PluginState,
    ) -> wasmtime::Result<text_components::interactivity::HoverEvent> {
        match self {
            HoverEvent::ShowText(resource) => {
                let text = state.resources.table.get(&resource)?.clone();
                Ok(text_components::interactivity::HoverEvent::show_text(text))
            }
        }
    }
}

impl From<Color> for text_components::format::Color {
    fn from(value: Color) -> Self {
        match value {
            Color::Black => Self::Black,
            Color::DarkBlue => Self::DarkBlue,
            Color::DarkGreen => Self::DarkGreen,
            Color::DarkAqua => Self::DarkAqua,
            Color::DarkRed => Self::DarkRed,
            Color::DarkPurple => Self::DarkPurple,
            Color::Gold => Self::Gold,
            Color::Gray => Self::Gray,
            Color::DarkGray => Self::DarkGray,
            Color::Blue => Self::Blue,
            Color::Green => Self::Green,
            Color::Aqua => Self::Aqua,
            Color::Red => Self::Red,
            Color::LightPurple => Self::LightPurple,
            Color::Yellow => Self::Yellow,
            Color::White => Self::White,
        }
    }
}

impl text_component::Host for PluginState {}

impl HostTextComponent for PluginState {
    fn new(&mut self) -> wasmtime::Result<Resource<TextComponent>> {
        self.resources
            .table
            .push(TextComponent::new())
            .map_err(Into::into)
    }

    fn plain(&mut self, text: String) -> wasmtime::Result<Resource<TextComponent>> {
        self.resources
            .table
            .push(TextComponent::plain(text))
            .map_err(Into::into)
    }

    fn add_child(
        &mut self,
        this: Resource<TextComponent>,
        child: Resource<TextComponent>,
    ) -> wasmtime::Result<()> {
        let child = self.resources.table.get(&child)?.clone();
        self.resources.table.get_mut(&this)?.add_child(child);
        Ok(())
    }

    fn add_children(
        &mut self,
        this: Resource<TextComponent>,
        children: Vec<Resource<TextComponent>>,
    ) -> wasmtime::Result<()> {
        let mut mapped_children = Vec::with_capacity(children.len());
        for child in children {
            let child = self.resources.table.get::<TextComponent>(&child)?.clone();
            mapped_children.push(child);
        }
        self.resources
            .table
            .get_mut(&this)?
            .add_children(mapped_children);
        Ok(())
    }

    fn insertion(
        &mut self,
        this: Resource<TextComponent>,
        insertion: String,
    ) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.insertion(insertion);
        Ok(())
    }

    fn click_event(
        &mut self,
        this: Resource<TextComponent>,
        click: ClickEvent,
    ) -> wasmtime::Result<()> {
        self.resources
            .table
            .get_mut(&this)?
            .click_event(click.into());
        Ok(())
    }

    fn hover_event(
        &mut self,
        this: Resource<TextComponent>,
        hover: HoverEvent,
    ) -> wasmtime::Result<()> {
        let hover = hover.into(self)?;
        self.resources.table.get_mut(&this)?.hover_event(hover);
        Ok(())
    }

    fn color(&mut self, this: Resource<TextComponent>, color: Color) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.color(color.into());
        Ok(())
    }

    fn color_hex(&mut self, this: Resource<TextComponent>, color: String) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.color_hex(&color);
        Ok(())
    }

    fn font(&mut self, this: Resource<TextComponent>, font: String) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.font(font);
        Ok(())
    }

    fn bold(&mut self, this: Resource<TextComponent>, value: bool) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.bold(value);
        Ok(())
    }

    fn italic(&mut self, this: Resource<TextComponent>, value: bool) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.italic(value);
        Ok(())
    }

    fn underlined(&mut self, this: Resource<TextComponent>, value: bool) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.underlined(value);
        Ok(())
    }

    fn strikethrough(
        &mut self,
        this: Resource<TextComponent>,
        value: bool,
    ) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.strikethrough(value);
        Ok(())
    }

    fn obfuscated(&mut self, this: Resource<TextComponent>, value: bool) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.obfuscated(value);
        Ok(())
    }

    fn shadow_color(
        &mut self,
        this: Resource<TextComponent>,
        a: u8,
        r: u8,
        g: u8,
        b: u8,
    ) -> wasmtime::Result<()> {
        self.resources
            .table
            .get_mut(&this)?
            .shadow_color(a, r, g, b);
        Ok(())
    }

    fn reset(&mut self, this: Resource<TextComponent>) -> wasmtime::Result<()> {
        self.resources.table.get_mut(&this)?.reset();
        Ok(())
    }

    fn clone(
        &mut self,
        this: Resource<TextComponent>,
    ) -> wasmtime::Result<Resource<TextComponent>> {
        self.resources
            .table
            .get(&this)
            .cloned()
            .and_then(|this| self.resources.table.push(this))
            .map_err(Into::into)
    }

    fn from_json(
        &mut self,
        json: String,
    ) -> wasmtime::Result<Result<Resource<TextComponent>, String>> {
        match serde_json::from_str::<text_components::TextComponent>(&json)
            .map_err(|err| err.to_string())
        {
            Ok(text) => Ok(Ok(self.resources.table.push(text)?)),
            Err(err) => Ok(Err(err)),
        }
    }

    fn to_json(&mut self, this: Resource<TextComponent>) -> wasmtime::Result<String> {
        let text = self.resources.table.get(&this)?.clone();
        let s = serde_json::to_string(&text)?;
        Ok(s)
    }

    fn drop(&mut self, rep: Resource<TextComponent>) -> wasmtime::Result<()> {
        if rep.owned() {
            self.resources.table.delete(rep)?;
        }
        Ok(())
    }
}
