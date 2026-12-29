
aggregate_result_alignment.x64:	file format elf64-x86-64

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

<results>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	pushq	%r14
               	pushq	%rbx
               	subq	$0xc0, %rsp
               	andq	$-0x20, %rsp
               	movsbq	%dil, %rbx
               	leaq	0x80(%rsp), %rcx
               	movl	%ebx, %eax
               	andl	$0xff, %eax
               	movb	%al, 0x80(%rsp)
               	movb	%al, 0x81(%rsp)
               	movb	%al, 0x82(%rsp)
               	movb	%al, 0x83(%rsp)
               	movb	%al, 0x84(%rsp)
               	movb	%al, 0x85(%rsp)
               	movb	%al, 0x86(%rsp)
               	movb	%al, 0x87(%rsp)
               	movb	%al, 0x88(%rsp)
               	movb	%al, 0x89(%rsp)
               	movb	%al, 0x8a(%rsp)
               	movb	%al, 0x8b(%rsp)
               	movb	%al, 0x8c(%rsp)
               	movb	%al, 0x8d(%rsp)
               	movb	%al, 0x8e(%rsp)
               	movb	%al, 0x8f(%rsp)
               	movb	%al, 0x90(%rsp)
               	movb	%al, 0x91(%rsp)
               	movb	%al, 0x92(%rsp)
               	movb	%al, 0x93(%rsp)
               	movb	%al, 0x94(%rsp)
               	movb	%al, 0x95(%rsp)
               	movb	%al, 0x96(%rsp)
               	movb	%al, 0x97(%rsp)
               	movb	%al, 0x98(%rsp)
               	movb	%al, 0x99(%rsp)
               	movb	%al, 0x9a(%rsp)
               	movb	%al, 0x9b(%rsp)
               	movb	%al, 0x9c(%rsp)
               	movb	%al, 0x9d(%rsp)
               	movb	%al, 0x9e(%rsp)
               	movb	%al, 0x9f(%rsp)
               	andq	$0xf, %rcx
               	leaq	0xa0(%rsp), %rdx
               	movb	%al, 0xa0(%rsp)
               	movb	%al, 0xa1(%rsp)
               	movb	%al, 0xa2(%rsp)
               	movb	%al, 0xa3(%rsp)
               	movb	%al, 0xa4(%rsp)
               	movb	%al, 0xa5(%rsp)
               	movb	%al, 0xa6(%rsp)
               	movb	%al, 0xa7(%rsp)
               	movb	%al, 0xa8(%rsp)
               	movb	%al, 0xa9(%rsp)
               	movb	%al, 0xaa(%rsp)
               	movb	%al, 0xab(%rsp)
               	movb	%al, 0xac(%rsp)
               	movb	%al, 0xad(%rsp)
               	movb	%al, 0xae(%rsp)
               	movb	%al, 0xaf(%rsp)
               	andq	$0xf, %rdx
               	leaq	(%rcx,%rdx), %r14
               	movq	%rbx, %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x40, %edx
               	callq	<addr>
               	leaq	(%rsp), %rax
               	andq	$0x1f, %rax
               	addq	%r14, %rax
               	testq	%rax, %rax
               	je	<addr>
               	addl	$0x3e8, %eax            # imm = 0x3E8
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%rbp
               	retq
               	movl	%ebx, %eax
               	andl	$0xff, %eax
               	movsbq	%al, %rax
               	leal	(%rax,%rax), %r14d
               	movq	%rbx, %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x40, %edx
               	callq	<addr>
               	movsbq	0x7f(%rsp), %rax
               	addl	%r14d, %eax
               	leal	(%rbx,%rbx,2), %ecx
               	subl	%ecx, %eax
               	jmp	<addr>

<probe2>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%rbx
               	subq	$0xc0, %rsp
               	andq	$-0x20, %rsp
               	movl	$0x3, %edi
               	movq	%rdi, -0x10(%rbp)
               	movq	%rdi, -0x8(%rbp)
               	leaq	(%rsp), %rcx
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movl	%ecx, %ebx
               	andl	$0x1f, %ebx
               	callq	<addr>
               	movq	-0x10(%rbp), %rcx
               	movq	-0x8(%rbp), %rdx
               	subl	%edx, %ecx
               	addl	%eax, %ecx
               	leaq	0x80(%rsp), %rax
               	movabsq	$0x303030303030303, %rdx # imm = 0x303030303030303
               	movq	%rdx, 0x80(%rsp)
               	movq	%rdx, 0x88(%rsp)
               	movq	%rdx, 0x90(%rsp)
               	movq	%rdx, 0x98(%rsp)
               	andl	$0xf, %eax
               	addl	%eax, %ecx
               	leaq	0xa0(%rsp), %rax
               	movq	%rdx, 0xa0(%rsp)
               	movq	%rdx, 0xa8(%rsp)
               	andl	$0xf, %eax
               	leal	(%rcx,%rax), %edx
               	leaq	0x40(%rsp), %rcx
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, 0x40(%rsp)
               	movq	%rax, 0x48(%rsp)
               	movq	%rax, 0x50(%rsp)
               	movq	%rax, 0x58(%rsp)
               	movq	%rax, 0x60(%rsp)
               	movq	%rax, 0x68(%rsp)
               	movq	%rax, 0x70(%rsp)
               	movq	%rax, 0x78(%rsp)
               	andl	$0x1f, %ecx
               	leal	(%rdx,%rcx), %eax
               	imull	$0x64, %ebx, %ecx
               	addl	%ecx, %eax
               	addl	$0x3, %eax
               	subl	$0x3, %eax
               	leaq	-0x20(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq

<probe_vla>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movslq	%edi, %rbx
               	movsbq	%sil, %r14
               	movq	%rbx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r15
               	subq	%r11, %r15
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r15, %rsp
               	movq	%r15, %rdi
               	movq	%rbx, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	leaq	-0x40(%rbp), %rcx
               	movl	%r14d, %eax
               	andl	$0xff, %eax
               	movb	%al, -0x40(%rbp)
               	movb	%al, -0x3f(%rbp)
               	movb	%al, -0x3e(%rbp)
               	movb	%al, -0x3d(%rbp)
               	movb	%al, -0x3c(%rbp)
               	movb	%al, -0x3b(%rbp)
               	movb	%al, -0x3a(%rbp)
               	movb	%al, -0x39(%rbp)
               	movb	%al, -0x38(%rbp)
               	movb	%al, -0x37(%rbp)
               	movb	%al, -0x36(%rbp)
               	movb	%al, -0x35(%rbp)
               	movb	%al, -0x34(%rbp)
               	movb	%al, -0x33(%rbp)
               	movb	%al, -0x32(%rbp)
               	movb	%al, -0x31(%rbp)
               	movb	%al, -0x30(%rbp)
               	movb	%al, -0x2f(%rbp)
               	movb	%al, -0x2e(%rbp)
               	movb	%al, -0x2d(%rbp)
               	movb	%al, -0x2c(%rbp)
               	movb	%al, -0x2b(%rbp)
               	movb	%al, -0x2a(%rbp)
               	movb	%al, -0x29(%rbp)
               	movb	%al, -0x28(%rbp)
               	movb	%al, -0x27(%rbp)
               	movb	%al, -0x26(%rbp)
               	movb	%al, -0x25(%rbp)
               	movb	%al, -0x24(%rbp)
               	movb	%al, -0x23(%rbp)
               	movb	%al, -0x22(%rbp)
               	movb	%al, -0x21(%rbp)
               	andl	$0xf, %ecx
               	leaq	-0x20(%rbp), %rdx
               	movb	%al, -0x20(%rbp)
               	movb	%al, -0x1f(%rbp)
               	movb	%al, -0x1e(%rbp)
               	movb	%al, -0x1d(%rbp)
               	movb	%al, -0x1c(%rbp)
               	movb	%al, -0x1b(%rbp)
               	movb	%al, -0x1a(%rbp)
               	movb	%al, -0x19(%rbp)
               	movb	%al, -0x18(%rbp)
               	movb	%al, -0x17(%rbp)
               	movb	%al, -0x16(%rbp)
               	movb	%al, -0x15(%rbp)
               	movb	%al, -0x14(%rbp)
               	movb	%al, -0x13(%rbp)
               	movb	%al, -0x12(%rbp)
               	movb	%al, -0x11(%rbp)
               	andl	$0xf, %edx
               	leal	(%rcx,%rdx), %eax
               	leal	-0x1(%rbx), %ecx
               	movslq	%ecx, %rcx
               	movsbq	(%r15,%rcx), %rcx
               	addl	%ecx, %eax
               	subl	%r14d, %eax
               	leaq	-0x60(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x20, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movl	$0x1, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	leave
               	retq
               	movl	$0x2, %edi
               	movq	%rdi, -0x20(%rbp)
               	callq	<addr>
               	movq	-0x20(%rbp), %rcx
               	subl	$0x2, %ecx
               	addl	%eax, %ecx
               	leaq	(%rsp), %rax
               	movl	$0x2, %esi
               	movabsq	$0x202020202020202, %rdx # imm = 0x202020202020202
               	movq	%rdx, (%rsp)
               	movq	%rdx, 0x8(%rsp)
               	movq	%rdx, 0x10(%rsp)
               	movq	%rdx, 0x18(%rsp)
               	andl	$0xf, %eax
               	addl	%eax, %ecx
               	leaq	0x40(%rsp), %rax
               	movq	%rdx, 0x40(%rsp)
               	movq	%rdx, 0x48(%rsp)
               	andl	$0xf, %eax
               	addl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movq	%rsi, %rax
               	leave
               	retq
               	movl	$0x3, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	leave
               	retq
               	movl	$0x4, %ecx
               	movq	%rcx, -0x18(%rbp)
               	movq	%rcx, -0x10(%rbp)
               	movq	%rcx, -0x8(%rbp)
               	movq	-0x18(%rbp), %rax
               	movq	-0x10(%rbp), %rdx
               	addl	%eax, %edx
               	movq	-0x8(%rbp), %rax
               	shll	%eax
               	subl	%eax, %edx
               	leaq	0x40(%rsp), %rax
               	movabsq	$0x404040404040404, %rsi # imm = 0x404040404040404
               	movq	%rsi, 0x40(%rsp)
               	movq	%rsi, 0x48(%rsp)
               	movq	%rsi, 0x50(%rsp)
               	movq	%rsi, 0x58(%rsp)
               	andl	$0xf, %eax
               	addl	%eax, %edx
               	leaq	0x60(%rsp), %rax
               	movq	%rsi, 0x60(%rsp)
               	movq	%rsi, 0x68(%rsp)
               	andl	$0xf, %eax
               	leal	(%rdx,%rax), %esi
               	leaq	(%rsp), %rdx
               	movabsq	$0x404040404040404, %rax # imm = 0x404040404040404
               	movq	%rax, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	andl	$0x1f, %edx
               	leal	(%rsi,%rdx), %eax
               	testl	%eax, %eax
               	je	<addr>
               	movq	%rcx, %rax
               	leave
               	retq
               	movl	$0x5, %edi
               	movl	$0x5, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	leave
               	retq
               	movl	$0x6, %edi
               	movl	$0x6, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	leave
               	retq
               	xorl	%eax, %eax
               	leave
               	retq
