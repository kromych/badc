
inline_asm_a64_call.aarch64:	file format elf64-littleaarch64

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

<bump>:
               	adrp	x0, <page>
               	mov	x1, #0x2a               // =42
               	str	w1, [x0, #0x20]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	stur	x30, [x29, #-0x10]
               	stp	x29, x30, [sp, #-0x10]!
               	bl	<addr>
               	ldp	x29, x30, [sp], #0x10
               	ldur	x30, [x29, #-0x10]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
