
alloca_arena_in_bounds.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%rbx
               	movl	$0x1f40, %edx           # imm = 0x1F40
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rbx
               	subq	%r11, %rbx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rbx, %rsp
               	movq	%rbx, %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movzbq	(%rbx,%rax), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x1(%rbx,%rax), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x2(%rbx,%rax), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x3(%rbx,%rax), %rdx
               	addq	%rdx, %rcx
               	addq	$0x4, %rax
               	cmpl	$0x1f40, %eax           # imm = 0x1F40
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	cmpl	$0x5dc0, %ecx           # imm = 0x5DC0
               	cmovneq	%rdx, %rax
               	leaq	-0x20(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
