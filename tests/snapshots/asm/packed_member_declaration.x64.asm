
packed_member_declaration.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	xorl	%eax, %eax
               	movq	$0x3, 0x8(%rsp)
               	movl	0x8(%rsp), %ecx
               	andl	$0xf00000ff, %ecx       # imm = 0xF00000FF
               	orl	$0x8000100, %ecx        # imm = 0x8000100
               	movl	%ecx, 0x8(%rsp)
               	movl	0xb(%rsp), %ecx
               	andl	$0xff00000f, %ecx       # imm = 0xFF00000F
               	orl	$0x7ffff0, %ecx         # imm = 0x7FFFF0
               	movl	%ecx, 0xb(%rsp)
               	movb	$0x4, 0xe(%rsp)
               	cmpb	$0x3, 0x8(%rsp)
               	jne	<addr>
               	movl	0x8(%rsp), %ecx
               	sarq	$0x8, %rcx
               	shlq	$0x2c, %rcx
               	sarq	$0x2c, %rcx
               	cmpl	$0xfff80001, %ecx       # imm = 0xFFF80001
               	jne	<addr>
               	movl	0xb(%rsp), %ecx
               	movq	%rcx, %rdx
               	sarq	$0x4, %rdx
               	shlq	$0x2c, %rdx
               	sarq	$0x2c, %rdx
               	cmpl	$0x7ffff, %edx          # imm = 0x7FFFF
               	jne	<addr>
               	andq	$-0xfffff1, %rcx        # imm = 0xFF00000F
               	orq	$0xfffff0, %rcx         # imm = 0xFFFFF0
               	movl	%ecx, 0xb(%rsp)
               	movl	0x8(%rsp), %ecx
               	sarq	$0x8, %rcx
               	shlq	$0x2c, %rcx
               	sarq	$0x2c, %rcx
               	cmpl	$0xfff80001, %ecx       # imm = 0xFFF80001
               	jne	<addr>
               	cmpb	$0x4, 0xe(%rsp)
               	je	<addr>
               	movl	$0x17, %eax
               	addq	$0x18, %rsp
               	retq
               	addq	$0x18, %rsp
               	retq
               	movl	$0x16, %eax
               	addq	$0x18, %rsp
               	retq
