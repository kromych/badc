
attribute_hot_cold.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<fast_path>:
               	add	x0, x0, #0x1
               	ret

<error_path>:
               	mov	x0, #0x29               // =41
               	ret

<hot_decl>:
               	lsl	x0, x0, #1
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	ret
