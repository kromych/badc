
pointer_to_array_typedef_deref_decays.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0x40]
               	mov	x0, sp
               	str	x0, [sp, #0x48]
               	ldr	x0, [sp, #0x40]
               	str	x0, [sp]
               	ldr	x0, [sp, #0x40]
               	str	x0, [sp, #0x38]
               	ldr	x1, [sp, #0x48]
               	ldr	x0, [sp, #0x40]
               	mov	x17, #0x4568            // =17768
               	movk	x17, #0x123, lsl #16
               	add	x0, x0, x17
               	str	x0, [x1]
               	add	x2, x0, #0x1
               	str	x2, [x1, #0x38]
               	ldr	x1, [sp]
               	mov	x17, #0x4567            // =17767
               	movk	x17, #0x123, lsl #16
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x1, [sp, #0x38]
               	mov	x17, #0x4568            // =17768
               	movk	x17, #0x123, lsl #16
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x4567            // =17767
               	movk	x17, #0x123, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x4568            // =17768
               	movk	x17, #0x123, lsl #16
               	cmp	x2, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
