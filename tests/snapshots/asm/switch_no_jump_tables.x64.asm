
switch_no_jump_tables.x64:	file format elf64-x86-64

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
               	movl	$0x3, %ecx
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x13, %ecx
               	jg	<addr>
               	cmpl	$0xf, %ecx
               	je	<addr>
               	leaq	-0x2(%rcx), %rax
               	leaq	-0x3(%rcx), %rdx
               	cmpl	$0xf, %ecx
               	cmovlq	%rax, %rdx
               	cmpl	$0xb, %ecx
               	jl	<addr>
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	cmpl	$0x12, %ecx
               	jl	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x13, %ecx
               	jl	<addr>
               	movl	$0x10, %eax
               	cmpl	%edx, %eax
               	je	<addr>
               	jmp	<addr>
               	movl	$0xf, %eax
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x11, %ecx
               	jl	<addr>
               	movl	$0xe, %eax
               	jmp	<addr>
               	movl	$0xd, %eax
               	jmp	<addr>
               	cmpl	$0xd, %ecx
               	jl	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0xe, %ecx
               	jl	<addr>
               	cmpl	$0xe, %ecx
               	je	<addr>
               	movq	$-0x1, %rax
               	jmp	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0xc, %ecx
               	jl	<addr>
               	movl	$0xa, %eax
               	jmp	<addr>
               	movl	$0x9, %eax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	cmpl	$0x7, %ecx
               	jl	<addr>
               	cmpl	$0x9, %ecx
               	jl	<addr>
               	cmpl	$0xa, %ecx
               	jl	<addr>
               	movl	$0x8, %eax
               	jmp	<addr>
               	movl	$0x7, %eax
               	jmp	<addr>
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	movl	$0x6, %eax
               	jmp	<addr>
               	movl	$0x5, %eax
               	nopl	(%rax)
               	jmp	<addr>
               	cmpl	$0x5, %ecx
               	jl	<addr>
               	cmpl	$0x6, %ecx
               	jl	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x3, %eax
               	nop
               	jmp	<addr>
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	nopl	(%rax)
               	cmpl	%edx, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	retq
