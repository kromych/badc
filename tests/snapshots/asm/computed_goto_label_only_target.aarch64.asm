
computed_goto_label_only_target.aarch64:	file format elf64-littleaarch64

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

<selected>:
               	adr	x0, <addr>
               	cbz	w1, <addr>
               	br	x0
               	mov	x0, #0x19               // =25
               	ret
               	mov	x0, #0xf                // =15
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	cmp	w0, #0x19
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
