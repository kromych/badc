
late_constant_arguments_reach_the_callee.aarch64:	file format elf64-littleaarch64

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

<f>:
               	mul	x0, x0, x1
               	ret

<h>:
               	mov	x0, #0x0                // =0
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x0, #0x4324             // =17188
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	mov	x17, #0xc96c            // =51564
               	cmp	x20, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
