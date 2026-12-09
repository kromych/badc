
qsort_scan_extend_dedup.x64:	file format elf64-x86-64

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

<qs>:
               	cmpl	%edx, %esi
               	jge	<addr>
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movq	%rdx, %r14
               	leal	(%rsi,%r14), %eax
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	sarq	%rax
               	movl	(%rbp,%rax,4), %eax
               	movq	%r14, %rdx
               	movq	%rsi, %rbx
               	cmpl	%edx, %ebx
               	jg	<addr>
               	movslq	%ebx, %rcx
               	nopl	(%rax,%rax)
               	cmpl	%eax, (%rbp,%rcx,4)
               	jge	<addr>
               	incl	%ebx
               	movslq	%ebx, %rcx
               	cmpl	%eax, (%rbp,%rcx,4)
               	jl	<addr>
               	movslq	%edx, %rdi
               	movl	(%rbp,%rdi,4), %r8d
               	nopl	(%rax)
               	cmpl	%eax, %r8d
               	jle	<addr>
               	decl	%edx
               	movslq	%edx, %rdi
               	movl	(%rbp,%rdi,4), %r8d
               	cmpl	%eax, %r8d
               	jg	<addr>
               	cmpl	%edx, %ebx
               	jg	<addr>
               	movl	(%rbp,%rcx,4), %r9d
               	movl	%r8d, (%rbp,%rcx,4)
               	movl	%r9d, (%rbp,%rdi,4)
               	incl	%ebx
               	decl	%edx
               	cmpl	%edx, %ebx
               	jle	<addr>
               	movq	%rbp, %rdi
               	callq	<addr>
               	movq	%rbx, %rsi
               	nopw	(%rax,%rax)
               	cmpl	%r14d, %esi
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	retq

<main>:
               	subq	$0x110, %rsp            # imm = 0x110
               	pushq	%rbx
               	movl	$0x3039, %ecx           # imm = 0x3039
               	xorl	%eax, %eax
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %esi
               	shrq	$0x10, %rsi
               	subl	$0x4000, %esi           # imm = 0x4000
               	movl	%esi, 0x10(%rsp,%rax,4)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %esi
               	shrq	$0x10, %rsi
               	subl	$0x4000, %esi           # imm = 0x4000
               	movl	%esi, 0x14(%rsp,%rax,4)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %esi
               	shrq	$0x10, %rsi
               	subl	$0x4000, %esi           # imm = 0x4000
               	movl	%esi, 0x18(%rsp,%rax,4)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %esi
               	shrq	$0x10, %rsi
               	subl	$0x4000, %esi           # imm = 0x4000
               	movl	%esi, 0x1c(%rsp,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rbx
               	movq	%rbx, %rdi
               	xorl	%esi, %esi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movl	$0x1, %eax
               	movl	0x10(%rsp,%rax,4), %ecx
               	cmpl	0xc(%rsp,%rax,4), %ecx
               	jl	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
