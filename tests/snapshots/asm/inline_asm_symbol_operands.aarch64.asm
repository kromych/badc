
inline_asm_symbol_operands.aarch64:	file format elf64-littleaarch64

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

<target>:
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x40]
               	add	x1, x1, #0x14
               	str	w1, [x0, #0x40]
               	ret

<starget>:
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x40]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x40]
               	ret

<main>:
               	str	x20, [sp, #-0x40]!
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	mov	x0, #0x15               // =21
               	str	w0, [sp, #0x28]
               	ldrsw	x20, [sp, #0x28]
               	str	x30, [sp, #0x10]
               	bl	<addr>
               	ldr	x30, [sp, #0x10]
               	str	x30, [sp, #0x10]
               	bl	<addr>
               	ldr	x30, [sp, #0x10]
               	str	x30, [sp, #0x10]
               	bl	<addr>
               	ldr	x30, [sp, #0x10]
               	mov	w0, w20
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x40]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrsw	x2, [x2]
               	add	x1, x1, x2
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrsw	x2, [x2]
               	add	x1, x1, x2
               	add	x0, x1, x0
               	sub	x0, x0, #0x9
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x20, [sp], #0x40
               	ret
