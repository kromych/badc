
runtime_range_designator.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x58, %rsp
               	xorl	%eax, %eax
               	movl	$0x1, <rip> # <addr>
               	movabsq	$0xb0000000b, %rdx      # imm = 0xB0000000B
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, 0x10(%rsp)
               	movq	%rdx, 0x18(%rsp)
               	movq	%rdx, 0x20(%rsp)
               	movq	%rdx, 0x28(%rsp)
               	movq	%rdx, 0x30(%rsp)
               	movq	%rdx, 0x38(%rsp)
               	movq	%rdx, 0x40(%rsp)
               	movl	$0xb, 0x48(%rsp)
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x65, %eax
               	addq	$0x58, %rsp
               	retq
               	nopl	(%rax)
               	cmpl	$0xb, 0x8(%rsp,%rax,4)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x11, %eax
               	jl	<addr>
               	movl	$0x2, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	$0x5, <rip> # <addr>
               	movss	<rip>, %xmm0
               	movss	%xmm0, 0x40(%rsp)
               	movl	0x40(%rsp), %ecx
               	movl	%ecx, 0x48(%rsp)
               	movss	0x40(%rsp), %xmm1
               	ucomiss	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movss	0x48(%rsp), %xmm1
               	ucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x58, %rsp
               	retq
               	movl	$0x1, <rip> # <addr>
               	movabsq	$0x1300000013, %rdx     # imm = 0x1300000013
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, 0x10(%rsp)
               	movq	%rdx, 0x18(%rsp)
               	movq	%rdx, 0x20(%rsp)
               	movq	%rdx, 0x28(%rsp)
               	movq	%rdx, 0x30(%rsp)
               	movq	%rdx, 0x38(%rsp)
               	movq	%rdx, 0x40(%rsp)
               	movl	$0x13, 0x48(%rsp)
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x69, %eax
               	addq	$0x58, %rsp
               	retq
               	nopw	(%rax,%rax)
               	cmpl	$0x13, 0x8(%rsp,%rax,4)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x11, %eax
               	jl	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	addq	$0x58, %rsp
               	retq
               	movl	$0xe, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
