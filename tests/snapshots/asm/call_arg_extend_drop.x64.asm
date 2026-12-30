
call_arg_extend_drop.x64:	file format elf64-x86-64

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

<fib>:
               	cmpl	$0x2, %edi
               	jl	<addr>
               	subq	$0x18, %rsp
               	leal	-0x1(%rdi), %ecx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	subl	$0x2, %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq
               	leal	-0x1(%rcx), %edx
               	cmpl	$0x2, %edx
               	jge	<addr>
               	leal	-0x2(%rcx), %edi
               	movq	%rdx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	addl	%edx, %eax
               	addl	%edx, %eax
               	addq	$0x18, %rsp
               	retq
               	leal	-0x1(%rdx), %ecx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	leal	-0x2(%rdx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addl	%ecx, %eax
               	addl	%eax, %ecx
               	addl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq
               	leal	%cs:-0x1(%rcx), %edx
               	cmpl	$0x2, %edx
               	jge	<addr>
               	leal	-0x2(%rcx), %edi
               	movq	%rdx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	addl	%edx, %eax
               	leal	(%rax,%rdx), %ecx
               	addl	%ecx, %eax
               	addl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq
               	leal	-0x1(%rdx), %ecx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	leal	-0x2(%rdx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addl	%ecx, %eax
               	addl	%eax, %ecx
               	addl	%ecx, %eax
               	addl	%eax, %ecx
               	addl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq
               	leal	-0x1(%rcx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	%rax, %rdx
               	movq	0x8(%rsp), %rcx
               	leal	-0x2(%rcx), %edi
               	movq	%rdx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	addl	%edx, %eax
               	leal	(%rax,%rdx), %ecx
               	addl	%ecx, %eax
               	addl	%eax, %ecx
               	addl	%ecx, %eax
               	addl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	%rdi, %rax
               	retq

<main>:
               	subq	$0x28, %rsp
               	movabsq	$0x7fffffff00000005, %rax # imm = 0x7FFFFFFF00000005
               	movq	%rax, 0x18(%rsp)
               	movq	0x18(%rsp), %rcx
               	leal	-0x1(%rcx), %eax
               	leal	0x1(%rcx), %edx
               	addl	%edx, %eax
               	cmpl	$0xa, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	leal	0xf(%rcx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	cmpl	$0x1a6d, %eax           # imm = 0x1A6D
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	leal	-0xc(%rcx), %eax
               	movslq	%eax, %rax
               	leaq	(%rax,%rax,2), %rax
               	cmpq	$-0x15, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	leal	0xeb(%rcx), %eax
               	movsbq	%al, %rax
               	subl	$0xff0, %ecx            # imm = 0xFF0
               	movswq	%cx, %rcx
               	imull	$0x64, %eax, %eax
               	addl	%ecx, %eax
               	cmpl	$0xffffe9d5, %eax       # imm = 0xFFFFE9D5
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
