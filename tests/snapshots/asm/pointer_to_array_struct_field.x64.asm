
pointer_to_array_struct_field.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rsi
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x10000, (%rsp)        # imm = 0x10000
               	movl	$0x30002, 0x4(%rsp)     # imm = 0x30002
               	movl	$0x50004, 0x8(%rsp)     # imm = 0x50004
               	movl	$0x70006, 0xc(%rsp)     # imm = 0x70006
               	movl	$0x650064, 0x10(%rsp)   # imm = 0x650064
               	movl	$0x670066, 0x14(%rsp)   # imm = 0x670066
               	movl	$0x690068, 0x18(%rsp)   # imm = 0x690068
               	movl	$0x6b006a, 0x1c(%rsp)   # imm = 0x6B006A
               	movl	$0xc900c8, 0x20(%rsp)   # imm = 0xC900C8
               	movl	$0xcb00ca, 0x24(%rsp)   # imm = 0xCB00CA
               	movl	$0xcd00cc, 0x28(%rsp)   # imm = 0xCD00CC
               	movl	$0xcf00ce, 0x2c(%rsp)   # imm = 0xCF00CE
               	movl	$0x12d012c, 0x30(%rsp)  # imm = 0x12D012C
               	movl	$0x12f012e, 0x34(%rsp)  # imm = 0x12F012E
               	movl	$0x1310130, 0x38(%rsp)  # imm = 0x1310130
               	movl	$0x1330132, 0x3c(%rsp)  # imm = 0x1330132
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rdx, %rax
               	shlq	$0x4, %rax
               	addq	%rsi, %rax
               	movswq	(%rax), %r8
               	imull	$0x64, %edx, %ecx
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	movl	$0x1, %r10d
               	movswq	0x2(%rax), %r8
               	leal	0x1(%rcx), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x2, %r10d
               	movswq	0x4(%rax), %r8
               	leal	0x2(%rcx), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x3, %r10d
               	movswq	%cs:0x6(%rax), %r8
               	leal	%cs:0x3(%rcx), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x4, %r10d
               	movswq	%cs:0x8(%rax), %r8
               	leal	%cs:0x4(%rcx), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x5, %r10d
               	movswq	%cs:0xa(%rax), %r8
               	leal	%cs:0x5(%rcx), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x6, %r10d
               	movswq	0xc(%rax), %r8
               	leal	0x6(%rcx), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	$0x7, %r8d
               	movswq	0xe(%rax), %rax
               	addl	$0x7, %ecx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	incq	%rdx
               	cmpl	$0x4, %edx
               	jl	<addr>
               	movw	$0xffff, (%rsp)         # imm = 0xFFFF
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	%r8, %rdi
               	movl	%edx, %eax
               	shll	$0x3, %eax
               	addl	$0xa, %eax
               	addl	%edi, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	%r10, %rdi
               	jmp	<addr>
               	movq	%r10, %rdi
               	jmp	<addr>
               	movq	%r10, %rdi
               	jmp	<addr>
               	movq	%r10, %rdi
               	jmp	<addr>
               	movq	%r10, %rdi
               	jmp	<addr>
               	movq	%r10, %rdi
               	jmp	<addr>
