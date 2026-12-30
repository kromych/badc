
file_scope_asm_string_operands.aarch64:	file format elf64-littleaarch64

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

<main>:
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	mov	x17, #0x4241            // =16961
               	movk	x17, #0x4300, lsl #16
               	movk	x17, #0x4544, lsl #32
               	movk	x17, #0x4600, lsl #48
               	eor	x1, x1, x17
               	ldr	x0, [x0, #0x8]
               	mov	x17, #0x4700            // =18176
               	movk	x17, #0x4948, lsl #16
               	movk	x17, #0x4a00, lsl #32
               	eor	x0, x0, x17
               	orr	x0, x1, x0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x2a               // =42
               	ret
