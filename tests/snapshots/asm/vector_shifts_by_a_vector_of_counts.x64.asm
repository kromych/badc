
vector_shifts_by_a_vector_of_counts.x64:	file format elf64-x86-64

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

<shifts_s8x16>:
               	subq	$0xc8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movsbq	(%rsi), %r9
               	movsbq	0x1(%rsi), %r10
               	movsbq	0x2(%rsi), %rbx
               	movsbq	0x3(%rsi), %rbp
               	movsbq	0x4(%rsi), %r13
               	movsbq	0x5(%rsi), %r12
               	movsbq	0x6(%rsi), %r11
               	movq	%r11, 0xd0(%rsp)
               	movsbq	0x7(%rsi), %r11
               	movq	%r11, 0xc8(%rsp)
               	movsbq	0x8(%rsi), %r11
               	movq	%r11, 0xc0(%rsp)
               	movsbq	0x9(%rsi), %r11
               	movq	%r11, 0xa8(%rsp)
               	movsbq	0xa(%rsi), %r11
               	movq	%r11, 0xa0(%rsp)
               	movsbq	0xb(%rsi), %r11
               	movq	%r11, 0x98(%rsp)
               	movsbq	0xc(%rsi), %r11
               	movq	%r11, 0x70(%rsp)
               	movsbq	0xd(%rsi), %r11
               	movq	%r11, 0x68(%rsp)
               	movsbq	0xe(%rsi), %r11
               	movq	%r11, 0x60(%rsp)
               	movsbq	0xf(%rsi), %r11
               	movq	%r11, 0x58(%rsp)
               	movsbq	(%rdx), %rcx
               	movsbq	0x1(%rdx), %rsi
               	movsbq	0x2(%rdx), %r8
               	movsbq	0x3(%rdx), %r11
               	movsbq	0x4(%rdx), %r14
               	movsbq	0x5(%rdx), %r15
               	movq	%r10, 0x48(%rsp)
               	movsbq	0x6(%rdx), %r10
               	movq	%r10, 0xe8(%rsp)
               	movsbq	0x7(%rdx), %r10
               	movq	%r10, 0xe0(%rsp)
               	movsbq	0x8(%rdx), %r10
               	movq	%r10, 0xd8(%rsp)
               	movsbq	0x9(%rdx), %r10
               	movq	%r10, 0xb8(%rsp)
               	movsbq	0xa(%rdx), %r10
               	movq	%r10, 0xb0(%rsp)
               	movsbq	0xb(%rdx), %r10
               	movq	%r10, 0x90(%rsp)
               	movsbq	0xc(%rdx), %r10
               	movq	%r10, 0x88(%rsp)
               	movsbq	0xd(%rdx), %r10
               	movq	%r10, 0x80(%rsp)
               	movsbq	0xe(%rdx), %r10
               	movq	%r10, 0x78(%rsp)
               	movsbq	0xf(%rdx), %rdx
               	leaq	0x30(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	shlxq	%rcx, %r9, %rax
               	movb	%al, 0x30(%rsp)
               	movq	0x48(%rsp), %r10
               	shlxq	%rsi, %r10, %rax
               	movb	%al, 0x31(%rsp)
               	shlxq	%r8, %rbx, %rax
               	movb	%al, 0x32(%rsp)
               	shlxq	%r11, %rbp, %rax
               	movb	%al, 0x33(%rsp)
               	shlxq	%r14, %r13, %rax
               	movb	%al, 0x34(%rsp)
               	shlxq	%r15, %r12, %rax
               	movb	%al, 0x35(%rsp)
               	movq	0xd0(%rsp), %rax
               	movq	%r10, 0x48(%rsp)
               	movq	0xe8(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x36(%rsp)
               	movq	0xc8(%rsp), %rax
               	movq	0xe0(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x37(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	0xd8(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x38(%rsp)
               	movq	0xa8(%rsp), %rax
               	movq	0xb8(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x39(%rsp)
               	movq	0xa0(%rsp), %rax
               	movq	0xb0(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3a(%rsp)
               	movq	0x98(%rsp), %rax
               	movq	0x90(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3b(%rsp)
               	movq	0x70(%rsp), %rax
               	movq	0x88(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3c(%rsp)
               	movq	0x68(%rsp), %rax
               	movq	0x80(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3d(%rsp)
               	movq	0x60(%rsp), %rax
               	movq	0x78(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3e(%rsp)
               	movq	0x58(%rsp), %rax
               	shlxq	%rdx, %rax, %rax
               	movb	%al, 0x3f(%rsp)
               	movq	0x50(%rsp), %r10
               	movups	(%r10), %xmm14
               	movups	%xmm14, (%rdi)
               	leaq	0x10(%rdi), %r10
               	movq	%r10, 0x50(%rsp)
               	leaq	0x30(%rsp), %rdi
               	sarxq	%rcx, %r9, %rax
               	movb	%al, 0x30(%rsp)
               	movq	0x48(%rsp), %r10
               	sarxq	%rsi, %r10, %rax
               	movb	%al, 0x31(%rsp)
               	sarxq	%r8, %rbx, %rax
               	movb	%al, 0x32(%rsp)
               	sarxq	%r11, %rbp, %rax
               	movb	%al, 0x33(%rsp)
               	sarxq	%r14, %r13, %rax
               	movb	%al, 0x34(%rsp)
               	sarxq	%r15, %r12, %rax
               	movb	%al, 0x35(%rsp)
               	movq	0xd0(%rsp), %rax
               	movq	0xe8(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x36(%rsp)
               	movq	0xc8(%rsp), %rax
               	movq	0xe0(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x37(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	0xd8(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x38(%rsp)
               	movq	0xa8(%rsp), %rax
               	movq	0xb8(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x39(%rsp)
               	movq	0xa0(%rsp), %rax
               	movq	0xb0(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x3a(%rsp)
               	movq	0x98(%rsp), %rax
               	movq	0x90(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x3b(%rsp)
               	movq	0x70(%rsp), %rax
               	movq	0x88(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x3c(%rsp)
               	movq	0x68(%rsp), %rax
               	movq	0x80(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x3d(%rsp)
               	movq	0x60(%rsp), %rax
               	movq	0x78(%rsp), %r10
               	sarxq	%r10, %rax, %rax
               	movb	%al, 0x3e(%rsp)
               	movq	0x58(%rsp), %rax
               	sarxq	%rdx, %rax, %rax
               	movb	%al, 0x3f(%rsp)
               	movq	0x50(%rsp), %r10
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%r10)
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xc8, %rsp
               	retq

<check_s8x16>:
               	subq	$0x50, %rsp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x11(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x21(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x12(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x22(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x13(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x23(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x14(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x24(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x15(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x25(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x16(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x26(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x17(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x27(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x18(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x19(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x29(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1b(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2b(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1d(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2d(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1e(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2e(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1f(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2f(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	callq	<addr>
               	xorl	%eax, %eax
               	movsbq	0x10(%rsp,%rax), %rcx
               	movsbq	0x20(%rsp,%rax), %rdx
               	shlxq	%rdx, %rcx, %rsi
               	movsbq	%sil, %rsi
               	sarxq	%rdx, %rcx, %rcx
               	movsbq	%cl, %rdx
               	movsbq	0x30(%rsp,%rax), %rdi
               	cmpl	%esi, %edi
               	jne	<addr>
               	movsbq	0x40(%rsp,%rax), %rcx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	incl	%ebx
               	cmpl	$0x14, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq

<shifts_u8x16>:
               	subq	$0xc8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movzbq	(%rsi), %r9
               	movzbq	0x1(%rsi), %r10
               	movzbq	0x2(%rsi), %rbx
               	movzbq	0x3(%rsi), %rbp
               	movzbq	0x4(%rsi), %r13
               	movzbq	0x5(%rsi), %r12
               	movzbq	0x6(%rsi), %r11
               	movq	%r11, 0xd0(%rsp)
               	movzbq	0x7(%rsi), %r11
               	movq	%r11, 0xc8(%rsp)
               	movzbq	0x8(%rsi), %r11
               	movq	%r11, 0xc0(%rsp)
               	movzbq	0x9(%rsi), %r11
               	movq	%r11, 0xa8(%rsp)
               	movzbq	0xa(%rsi), %r11
               	movq	%r11, 0xa0(%rsp)
               	movzbq	0xb(%rsi), %r11
               	movq	%r11, 0x98(%rsp)
               	movzbq	0xc(%rsi), %r11
               	movq	%r11, 0x70(%rsp)
               	movzbq	0xd(%rsi), %r11
               	movq	%r11, 0x68(%rsp)
               	movzbq	0xe(%rsi), %r11
               	movq	%r11, 0x60(%rsp)
               	movzbq	0xf(%rsi), %r11
               	movq	%r11, 0x58(%rsp)
               	movzbq	(%rdx), %rcx
               	movzbq	0x1(%rdx), %rsi
               	movzbq	0x2(%rdx), %r8
               	movzbq	0x3(%rdx), %r11
               	movzbq	0x4(%rdx), %r14
               	movzbq	0x5(%rdx), %r15
               	movq	%r10, 0x48(%rsp)
               	movzbq	0x6(%rdx), %r10
               	movq	%r10, 0xe8(%rsp)
               	movzbq	0x7(%rdx), %r10
               	movq	%r10, 0xe0(%rsp)
               	movzbq	0x8(%rdx), %r10
               	movq	%r10, 0xd8(%rsp)
               	movzbq	0x9(%rdx), %r10
               	movq	%r10, 0xb8(%rsp)
               	movzbq	0xa(%rdx), %r10
               	movq	%r10, 0xb0(%rsp)
               	movzbq	0xb(%rdx), %r10
               	movq	%r10, 0x90(%rsp)
               	movzbq	0xc(%rdx), %r10
               	movq	%r10, 0x88(%rsp)
               	movzbq	0xd(%rdx), %r10
               	movq	%r10, 0x80(%rsp)
               	movzbq	0xe(%rdx), %r10
               	movq	%r10, 0x78(%rsp)
               	movzbq	0xf(%rdx), %rdx
               	leaq	0x30(%rsp), %r10
               	movq	%r10, 0x50(%rsp)
               	shlxq	%rcx, %r9, %rax
               	movb	%al, 0x30(%rsp)
               	movq	0x48(%rsp), %r10
               	shlxq	%rsi, %r10, %rax
               	movb	%al, 0x31(%rsp)
               	shlxq	%r8, %rbx, %rax
               	movb	%al, 0x32(%rsp)
               	shlxq	%r11, %rbp, %rax
               	movb	%al, 0x33(%rsp)
               	shlxq	%r14, %r13, %rax
               	movb	%al, 0x34(%rsp)
               	shlxq	%r15, %r12, %rax
               	movb	%al, 0x35(%rsp)
               	movq	0xd0(%rsp), %rax
               	movq	%r10, 0x48(%rsp)
               	movq	0xe8(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x36(%rsp)
               	movq	0xc8(%rsp), %rax
               	movq	0xe0(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x37(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	0xd8(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x38(%rsp)
               	movq	0xa8(%rsp), %rax
               	movq	0xb8(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x39(%rsp)
               	movq	0xa0(%rsp), %rax
               	movq	0xb0(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3a(%rsp)
               	movq	0x98(%rsp), %rax
               	movq	0x90(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3b(%rsp)
               	movq	0x70(%rsp), %rax
               	movq	0x88(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3c(%rsp)
               	movq	0x68(%rsp), %rax
               	movq	0x80(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3d(%rsp)
               	movq	0x60(%rsp), %rax
               	movq	0x78(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movb	%al, 0x3e(%rsp)
               	movq	0x58(%rsp), %rax
               	shlxq	%rdx, %rax, %rax
               	movb	%al, 0x3f(%rsp)
               	movq	0x50(%rsp), %r10
               	movups	(%r10), %xmm14
               	movups	%xmm14, (%rdi)
               	leaq	0x10(%rdi), %r10
               	movq	%r10, 0x50(%rsp)
               	leaq	0x30(%rsp), %rdi
               	shrxq	%rcx, %r9, %rax
               	movb	%al, 0x30(%rsp)
               	movq	0x48(%rsp), %r10
               	shrxq	%rsi, %r10, %rax
               	movb	%al, 0x31(%rsp)
               	shrxq	%r8, %rbx, %rax
               	movb	%al, 0x32(%rsp)
               	shrxq	%r11, %rbp, %rax
               	movb	%al, 0x33(%rsp)
               	shrxq	%r14, %r13, %rax
               	movb	%al, 0x34(%rsp)
               	shrxq	%r15, %r12, %rax
               	movb	%al, 0x35(%rsp)
               	movq	0xd0(%rsp), %rax
               	movq	0xe8(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x36(%rsp)
               	movq	0xc8(%rsp), %rax
               	movq	0xe0(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x37(%rsp)
               	movq	0xc0(%rsp), %rax
               	movq	0xd8(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x38(%rsp)
               	movq	0xa8(%rsp), %rax
               	movq	0xb8(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x39(%rsp)
               	movq	0xa0(%rsp), %rax
               	movq	0xb0(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x3a(%rsp)
               	movq	0x98(%rsp), %rax
               	movq	0x90(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x3b(%rsp)
               	movq	0x70(%rsp), %rax
               	movq	0x88(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x3c(%rsp)
               	movq	0x68(%rsp), %rax
               	movq	0x80(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x3d(%rsp)
               	movq	0x60(%rsp), %rax
               	movq	0x78(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movb	%al, 0x3e(%rsp)
               	movq	0x58(%rsp), %rax
               	shrxq	%rdx, %rax, %rax
               	movb	%al, 0x3f(%rsp)
               	movq	0x50(%rsp), %r10
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%r10)
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xc8, %rsp
               	retq

<check_u8x16>:
               	subq	$0x50, %rsp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x11(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x21(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x12(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x22(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x13(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x23(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x14(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x24(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x15(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x25(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x16(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x26(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x17(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x27(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x18(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x19(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x29(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1b(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2b(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1d(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2d(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1e(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2e(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movb	%al, 0x1f(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x7, %eax
               	movb	%al, 0x2f(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	callq	<addr>
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rcx
               	movzbq	0x20(%rsp,%rax), %rdx
               	shlxq	%rdx, %rcx, %rsi
               	andl	$0xff, %esi
               	shrxq	%rdx, %rcx, %rcx
               	andl	$0xff, %ecx
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%esi, %edi
               	jne	<addr>
               	movzbq	%cs:0x40(%rsp,%rax), %rdx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	incl	%ebx
               	cmpl	$0x14, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq

<shifts_s16x8>:
               	subq	$0x68, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movswq	(%rsi), %rbp
               	movswq	0x2(%rsi), %r15
               	movswq	0x4(%rsi), %r13
               	movswq	0x6(%rsi), %r10
               	movq	%r10, 0x78(%rsp)
               	movswq	0x8(%rsi), %r10
               	movq	%r10, 0x68(%rsp)
               	movswq	0xa(%rsi), %r10
               	movq	%r10, 0x58(%rsp)
               	movswq	0xc(%rsi), %r10
               	movq	%r10, 0x50(%rsp)
               	movswq	0xe(%rsi), %r10
               	movq	%r10, 0x40(%rsp)
               	movswq	(%rdx), %r10
               	movswq	0x2(%rdx), %r11
               	movswq	0x4(%rdx), %r14
               	movswq	0x6(%rdx), %r12
               	movswq	0x8(%rdx), %r9
               	movq	%r9, 0x80(%rsp)
               	movswq	0xa(%rdx), %r9
               	movq	%r9, 0x70(%rsp)
               	movswq	0xc(%rdx), %r9
               	movq	%r9, 0x60(%rsp)
               	movswq	0xe(%rdx), %r9
               	movq	%r9, 0x48(%rsp)
               	shlxq	%r10, %rbp, %rax
               	shlxq	%r11, %r15, %r9
               	movq	%r9, 0x88(%rsp)
               	shlxq	%r14, %r13, %rbx
               	movq	0x78(%rsp), %r9
               	shlxq	%r12, %r9, %r9
               	movq	0x68(%rsp), %r8
               	movq	%r10, 0x38(%rsp)
               	movq	0x80(%rsp), %r10
               	shlxq	%r10, %r8, %r8
               	movq	0x58(%rsp), %rsi
               	movq	0x70(%rsp), %r10
               	shlxq	%r10, %rsi, %rsi
               	movq	0x50(%rsp), %rdx
               	movq	0x60(%rsp), %r10
               	shlxq	%r10, %rdx, %rdx
               	movq	0x40(%rsp), %rcx
               	movq	0x48(%rsp), %r10
               	shlxq	%r10, %rcx, %rcx
               	movw	%ax, (%rdi)
               	movq	%r11, 0x30(%rsp)
               	movq	0x88(%rsp), %r11
               	movw	%r11w, 0x2(%rdi)
               	movw	%bx, 0x4(%rdi)
               	movw	%r9w, 0x6(%rdi)
               	movw	%r8w, 0x8(%rdi)
               	movw	%si, 0xa(%rdi)
               	movw	%dx, 0xc(%rdi)
               	movw	%cx, 0xe(%rdi)
               	movq	0x38(%rsp), %r10
               	sarxq	%r10, %rbp, %rax
               	movq	0x30(%rsp), %r11
               	sarxq	%r11, %r15, %r11
               	sarxq	%r14, %r13, %r10
               	movq	0x78(%rsp), %r9
               	sarxq	%r12, %r9, %r9
               	movq	0x68(%rsp), %r8
               	movq	0x80(%rsp), %r15
               	sarxq	%r15, %r8, %r8
               	movq	0x58(%rsp), %rsi
               	movq	0x70(%rsp), %r15
               	sarxq	%r15, %rsi, %rsi
               	movq	0x50(%rsp), %rdx
               	movq	0x60(%rsp), %r15
               	sarxq	%r15, %rdx, %rdx
               	movq	0x40(%rsp), %rcx
               	movq	0x48(%rsp), %r15
               	sarxq	%r15, %rcx, %rcx
               	movw	%ax, 0x10(%rdi)
               	movw	%r11w, 0x12(%rdi)
               	movw	%r10w, 0x14(%rdi)
               	movw	%r9w, 0x16(%rdi)
               	movw	%r8w, 0x18(%rdi)
               	movw	%si, 0x1a(%rdi)
               	movw	%dx, 0x1c(%rdi)
               	movw	%cx, 0x1e(%rdi)
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x68, %rsp
               	retq

<check_s16x8>:
               	subq	$0x50, %rsp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x12(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x22(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x14(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x24(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x16(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x26(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x18(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x1a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x2a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x1c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x2c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x1e(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x2e(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	callq	<addr>
               	xorl	%eax, %eax
               	movswq	0x10(%rsp,%rax,2), %rcx
               	movswq	0x20(%rsp,%rax,2), %rdx
               	shlxq	%rdx, %rcx, %rsi
               	movswq	%si, %rsi
               	sarxq	%rdx, %rcx, %rcx
               	movswq	%cx, %rdx
               	movswq	0x30(%rsp,%rax,2), %rdi
               	cmpl	%esi, %edi
               	jne	<addr>
               	movswq	0x40(%rsp,%rax,2), %rcx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	incl	%ebx
               	cmpl	$0x14, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
               	movl	$0x6, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
               	movl	$0x5, %eax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq

<shifts_u16x16>:
               	subq	$0xd8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movzwq	(%rsi), %r8
               	movzwq	0x2(%rsi), %r9
               	movzwq	0x4(%rsi), %rbx
               	movzwq	0x6(%rsi), %rbp
               	movzwq	0x8(%rsi), %r12
               	movzwq	0xa(%rsi), %r10
               	movq	%r10, 0xf8(%rsp)
               	movzwq	0xc(%rsi), %r10
               	movq	%r10, 0xf0(%rsp)
               	movzwq	0xe(%rsi), %r10
               	movq	%r10, 0xd8(%rsp)
               	movzwq	0x10(%rsi), %r10
               	movq	%r10, 0xd0(%rsp)
               	movzwq	0x12(%rsi), %r10
               	movq	%r10, 0xc8(%rsp)
               	movzwq	0x14(%rsi), %r10
               	movq	%r10, 0xa8(%rsp)
               	movzwq	0x16(%rsi), %r10
               	movq	%r10, 0xa0(%rsp)
               	movzwq	0x18(%rsi), %r10
               	movq	%r10, 0x98(%rsp)
               	movzwq	0x1a(%rsi), %r10
               	movq	%r10, 0x78(%rsp)
               	movzwq	0x1c(%rsi), %r10
               	movq	%r10, 0x70(%rsp)
               	movzwq	0x1e(%rsi), %r10
               	movq	%r10, 0x68(%rsp)
               	movzwq	(%rdx), %rcx
               	movzwq	0x2(%rdx), %rsi
               	movzwq	0x4(%rdx), %r10
               	movzwq	0x6(%rdx), %r11
               	movzwq	0x8(%rdx), %r14
               	movzwq	0xa(%rdx), %r15
               	movzwq	0xc(%rdx), %r13
               	movq	%r10, 0x58(%rsp)
               	movzwq	0xe(%rdx), %r10
               	movq	%r10, 0xe8(%rsp)
               	movzwq	0x10(%rdx), %r10
               	movq	%r10, 0xe0(%rsp)
               	movzwq	0x12(%rdx), %r10
               	movq	%r10, 0xc0(%rsp)
               	movzwq	0x14(%rdx), %r10
               	movq	%r10, 0xb8(%rsp)
               	movzwq	0x16(%rdx), %r10
               	movq	%r10, 0xb0(%rsp)
               	movzwq	0x18(%rdx), %r10
               	movq	%r10, 0x90(%rsp)
               	movzwq	0x1a(%rdx), %r10
               	movq	%r10, 0x88(%rsp)
               	movzwq	0x1c(%rdx), %r10
               	movq	%r10, 0x80(%rsp)
               	movzwq	0x1e(%rdx), %rdx
               	leaq	0x30(%rsp), %r10
               	movq	%r10, 0x60(%rsp)
               	shlxq	%rcx, %r8, %rax
               	movw	%ax, 0x30(%rsp)
               	shlxq	%rsi, %r9, %rax
               	movw	%ax, 0x32(%rsp)
               	movq	0x58(%rsp), %r10
               	shlxq	%r10, %rbx, %rax
               	movw	%ax, 0x34(%rsp)
               	shlxq	%r11, %rbp, %rax
               	movw	%ax, 0x36(%rsp)
               	shlxq	%r14, %r12, %rax
               	movw	%ax, 0x38(%rsp)
               	movq	0xf8(%rsp), %rax
               	shlxq	%r15, %rax, %rax
               	movw	%ax, 0x3a(%rsp)
               	movq	0xf0(%rsp), %rax
               	shlxq	%r13, %rax, %rax
               	movw	%ax, 0x3c(%rsp)
               	movq	0xd8(%rsp), %rax
               	movq	%r10, 0x58(%rsp)
               	movq	0xe8(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movw	%ax, 0x3e(%rsp)
               	movq	0xd0(%rsp), %rax
               	movq	0xe0(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movw	%ax, 0x40(%rsp)
               	movq	0xc8(%rsp), %rax
               	movq	0xc0(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movw	%ax, 0x42(%rsp)
               	movq	0xa8(%rsp), %rax
               	movq	0xb8(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movw	%ax, 0x44(%rsp)
               	movq	0xa0(%rsp), %rax
               	movq	0xb0(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movw	%ax, 0x46(%rsp)
               	movq	0x98(%rsp), %rax
               	movq	0x90(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movw	%ax, 0x48(%rsp)
               	movq	0x78(%rsp), %rax
               	movq	0x88(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movw	%ax, 0x4a(%rsp)
               	movq	0x70(%rsp), %rax
               	movq	0x80(%rsp), %r10
               	shlxq	%r10, %rax, %rax
               	movw	%ax, 0x4c(%rsp)
               	movq	0x68(%rsp), %rax
               	shlxq	%rdx, %rax, %rax
               	movw	%ax, 0x4e(%rsp)
               	movq	0x60(%rsp), %r10
               	movups	(%r10), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%r10), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	leaq	0x20(%rdi), %r10
               	movq	%r10, 0x60(%rsp)
               	leaq	0x30(%rsp), %rdi
               	shrxq	%rcx, %r8, %rax
               	movw	%ax, 0x30(%rsp)
               	shrxq	%rsi, %r9, %rax
               	movw	%ax, 0x32(%rsp)
               	movq	0x58(%rsp), %r10
               	shrxq	%r10, %rbx, %rax
               	movw	%ax, 0x34(%rsp)
               	shrxq	%r11, %rbp, %rax
               	movw	%ax, 0x36(%rsp)
               	shrxq	%r14, %r12, %rax
               	movw	%ax, 0x38(%rsp)
               	movq	0xf8(%rsp), %rax
               	shrxq	%r15, %rax, %rax
               	movw	%ax, 0x3a(%rsp)
               	movq	0xf0(%rsp), %rax
               	shrxq	%r13, %rax, %rax
               	movw	%ax, 0x3c(%rsp)
               	movq	0xd8(%rsp), %rax
               	movq	0xe8(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movw	%ax, 0x3e(%rsp)
               	movq	0xd0(%rsp), %rax
               	movq	0xe0(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movw	%ax, 0x40(%rsp)
               	movq	0xc8(%rsp), %rax
               	movq	0xc0(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movw	%ax, 0x42(%rsp)
               	movq	0xa8(%rsp), %rax
               	movq	0xb8(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movw	%ax, 0x44(%rsp)
               	movq	0xa0(%rsp), %rax
               	movq	0xb0(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movw	%ax, 0x46(%rsp)
               	movq	0x98(%rsp), %rax
               	movq	0x90(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movw	%ax, 0x48(%rsp)
               	movq	0x78(%rsp), %rax
               	movq	0x88(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movw	%ax, 0x4a(%rsp)
               	movq	0x70(%rsp), %rax
               	movq	0x80(%rsp), %r10
               	shrxq	%r10, %rax, %rax
               	movw	%ax, 0x4c(%rsp)
               	movq	0x68(%rsp), %rax
               	shrxq	%rdx, %rax, %rax
               	movw	%ax, 0x4e(%rsp)
               	movq	0x60(%rsp), %r10
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%r10)
               	movups	0x10(%rdi), %xmm14
               	movups	%xmm14, 0x10(%r10)
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xd8, %rsp
               	retq

<check_u16x16>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x8, %rsp
               	pushq	%rbx
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, (%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x2(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x22(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x4(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x24(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x6(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x26(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x8(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0xa(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x2a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0xc(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x2c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0xe(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x2e(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x12(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x32(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x14(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x34(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x16(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x36(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x18(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x38(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x1a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x3a(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x1c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x3c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movw	%ax, 0x1e(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0xf, %eax
               	movw	%ax, 0x3e(%rsp)
               	leaq	0x40(%rsp), %rdi
               	leaq	(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	callq	<addr>
               	xorl	%eax, %eax
               	movzwq	(%rsp,%rax,2), %rcx
               	movzwq	0x20(%rsp,%rax,2), %rdx
               	shlxq	%rdx, %rcx, %rsi
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	shrxq	%rdx, %rcx, %rcx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movzwq	0x40(%rsp,%rax,2), %rdi
               	cmpl	%esi, %edi
               	jne	<addr>
               	movzwq	0x60(%rsp,%rax,2), %rdx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	incl	%ebx
               	nopl	(%rax)
               	cmpl	$0x14, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x8, %eax
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x7, %eax
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq

<shifts_s32x8>:
               	vmovups	(%rsi), %ymm0
               	vmovups	(%rdx), %ymm1
               	vpsllvd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rdi)
               	vpsravd	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x20(%rdi)
               	vzeroupper
               	retq

<check_s32x8>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x8, %rsp
               	pushq	%rbx
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movl	%eax, (%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x1f, %eax
               	movl	%eax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movl	%eax, 0x4(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x1f, %eax
               	movl	%eax, 0x24(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movl	%eax, 0x8(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x1f, %eax
               	movl	%eax, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movl	%eax, 0xc(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x1f, %eax
               	movl	%eax, 0x2c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movl	%eax, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x1f, %eax
               	movl	%eax, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movl	%eax, 0x14(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x1f, %eax
               	movl	%eax, 0x34(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movl	%eax, 0x18(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x1f, %eax
               	movl	%eax, 0x38(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movl	%eax, 0x1c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	andl	$0x1f, %eax
               	movl	%eax, 0x3c(%rsp)
               	leaq	0x40(%rsp), %rdi
               	leaq	(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	callq	<addr>
               	xorl	%eax, %eax
               	movslq	(%rsp,%rax,4), %rcx
               	movslq	0x20(%rsp,%rax,4), %rdx
               	shlxq	%rdx, %rcx, %rsi
               	sarxq	%rdx, %rcx, %rdx
               	cmpl	%esi, 0x40(%rsp,%rax,4)
               	jne	<addr>
               	cmpl	%edx, 0x60(%rsp,%rax,4)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	incl	%ebx
               	cmpl	$0x14, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0xa, %eax
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x9, %eax
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq

<shifts_u32x4>:
               	movups	(%rsi), %xmm0
               	movups	(%rdx), %xmm1
               	vpsllvd	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rdi)
               	vpsrlvd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x10(%rdi)
               	retq

<check_u32x4>:
               	subq	$0x68, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rbp # imm = 0x14057B7EF767814F
               	addq	%rax, %rbp
               	movq	%rbp, <rip> # <addr>
               	shrq	$0xb, %rbp
               	movl	%ebp, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %r14
               	andq	$0x1f, %r14
               	movl	%r14d, 0x40(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r15 # imm = 0x14057B7EF767814F
               	addq	%rax, %r15
               	movq	%r15, <rip> # <addr>
               	shrq	$0xb, %r15
               	movl	%r15d, 0x34(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %r13
               	andq	$0x1f, %r13
               	movl	%r13d, 0x44(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r12 # imm = 0x14057B7EF767814F
               	addq	%rax, %r12
               	movq	%r12, <rip> # <addr>
               	shrq	$0xb, %r12
               	movl	%r12d, 0x38(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %rcx
               	andq	$0x1f, %rcx
               	movl	%ecx, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	addq	%rax, %rdx
               	movq	%rdx, <rip> # <addr>
               	shrq	$0xb, %rdx
               	movl	%edx, 0x3c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %rsi
               	andq	$0x1f, %rsi
               	movl	%esi, 0x4c(%rsp)
               	movq	%rcx, 0x88(%rsp)
               	movq	%rdx, 0x80(%rsp)
               	movq	%rsi, 0x78(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	leaq	0x40(%rsp), %rdx
               	callq	<addr>
               	movq	0x88(%rsp), %rcx
               	movq	0x80(%rsp), %rdx
               	movq	0x78(%rsp), %rsi
               	shlxq	%r14, %rbp, %rax
               	movl	%ebp, %edi
               	shrxq	%r14, %rdi, %rdi
               	cmpl	%eax, 0x50(%rsp)
               	jne	<addr>
               	cmpl	%edi, 0x60(%rsp)
               	jne	<addr>
               	shlxq	%r13, %r15, %rax
               	movl	%r15d, %edi
               	shrxq	%r13, %rdi, %rdi
               	cmpl	%eax, 0x54(%rsp)
               	jne	<addr>
               	cmpl	%edi, 0x64(%rsp)
               	jne	<addr>
               	shlxq	%rcx, %r12, %rax
               	movl	%r12d, %edi
               	shrxq	%rcx, %rdi, %rcx
               	cmpl	%eax, 0x58(%rsp)
               	jne	<addr>
               	cmpl	%ecx, 0x68(%rsp)
               	jne	<addr>
               	shlxq	%rsi, %rdx, %rax
               	movl	%edx, %ecx
               	shrxq	%rsi, %rcx, %rcx
               	cmpl	%eax, 0x5c(%rsp)
               	jne	<addr>
               	cmpl	%ecx, 0x6c(%rsp)
               	jne	<addr>
               	incl	%ebx
               	cmpl	$0x14, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x68, %rsp
               	retq
               	movl	$0xc, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x68, %rsp
               	retq
               	movl	$0xb, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x68, %rsp
               	retq

<shifts_s64x2>:
               	movups	(%rsi), %xmm0
               	movups	(%rdx), %xmm1
               	vpsllvq	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, (%rdi)
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rcx
               	sarxq	%rcx, %rax, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	vpextrq	$0x1, %xmm1, %rdx
               	sarxq	%rdx, %rcx, %rcx
               	movq	%rax, 0x10(%rdi)
               	movq	%rcx, 0x18(%rdi)
               	retq

<check_s64x2>:
               	subq	$0x50, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rbp # imm = 0x14057B7EF767814F
               	addq	%rax, %rbp
               	movq	%rbp, <rip> # <addr>
               	shrq	$0xb, %rbp
               	movq	%rbp, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %r14
               	andq	$0x3f, %r14
               	movq	%r14, 0x40(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r15 # imm = 0x14057B7EF767814F
               	addq	%rax, %r15
               	movq	%r15, <rip> # <addr>
               	shrq	$0xb, %r15
               	movq	%r15, 0x38(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %r13
               	andq	$0x3f, %r13
               	movq	%r13, 0x48(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	leaq	0x40(%rsp), %rdx
               	callq	<addr>
               	shlxq	%r14, %rbp, %rax
               	sarxq	%r14, %rbp, %rcx
               	cmpq	%rax, 0x50(%rsp)
               	jne	<addr>
               	cmpq	%rcx, 0x60(%rsp)
               	jne	<addr>
               	shlxq	%r13, %r15, %rax
               	sarxq	%r13, %r15, %rcx
               	nopw	(%rax,%rax)
               	cmpq	%rax, 0x58(%rsp)
               	jne	<addr>
               	cmpq	%rcx, 0x68(%rsp)
               	jne	<addr>
               	incl	%ebx
               	cmpl	$0x14, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0xe, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq
               	movl	$0xd, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq

<shifts_u64x4>:
               	vmovups	(%rsi), %ymm0
               	vmovups	(%rdx), %ymm1
               	vpsllvq	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rdi)
               	vpsrlvq	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x20(%rdi)
               	vzeroupper
               	retq

<check_u64x4>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r14 # imm = 0x14057B7EF767814F
               	addq	%rax, %r14
               	movq	%r14, <rip> # <addr>
               	shrq	$0xb, %r14
               	movq	%r14, (%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %r15
               	andq	$0x3f, %r15
               	movq	%r15, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r13 # imm = 0x14057B7EF767814F
               	addq	%rax, %r13
               	movq	%r13, <rip> # <addr>
               	shrq	$0xb, %r13
               	movq	%r13, 0x8(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %r12
               	andq	$0x3f, %r12
               	movq	%r12, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rcx # imm = 0x14057B7EF767814F
               	addq	%rax, %rcx
               	movq	%rcx, <rip> # <addr>
               	shrq	$0xb, %rcx
               	movq	%rcx, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %rdx
               	andq	$0x3f, %rdx
               	movq	%rdx, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rsi # imm = 0x14057B7EF767814F
               	addq	%rax, %rsi
               	movq	%rsi, <rip> # <addr>
               	shrq	$0xb, %rsi
               	movq	%rsi, 0x18(%rsp)
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shrq	$0xb, %rax
               	movq	%rax, %rdi
               	andq	$0x3f, %rdi
               	movq	%rdi, 0x38(%rsp)
               	movq	%rcx, -0x8(%rbp)
               	movq	%rdx, -0x10(%rbp)
               	movq	%rsi, -0x18(%rbp)
               	movq	%rdi, -0x20(%rbp)
               	leaq	0x40(%rsp), %rdi
               	leaq	(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	callq	<addr>
               	movq	-0x8(%rbp), %rcx
               	movq	-0x10(%rbp), %rdx
               	movq	-0x18(%rbp), %rsi
               	movq	-0x20(%rbp), %rdi
               	shlxq	%r15, %r14, %rax
               	shrxq	%r15, %r14, %r8
               	cmpq	%rax, 0x40(%rsp)
               	jne	<addr>
               	cmpq	%r8, 0x60(%rsp)
               	jne	<addr>
               	shlxq	%r12, %r13, %rax
               	shrxq	%r12, %r13, %r8
               	cmpq	%rax, 0x48(%rsp)
               	jne	<addr>
               	cmpq	%r8, 0x68(%rsp)
               	jne	<addr>
               	shlxq	%rdx, %rcx, %rax
               	shrxq	%rdx, %rcx, %rcx
               	cmpq	%rax, 0x50(%rsp)
               	jne	<addr>
               	cmpq	%rcx, 0x70(%rsp)
               	jne	<addr>
               	shlxq	%rdi, %rsi, %rax
               	shrxq	%rdi, %rsi, %rcx
               	nop
               	cmpq	%rax, 0x58(%rsp)
               	jne	<addr>
               	cmpq	%rcx, 0x78(%rsp)
               	jne	<addr>
               	incl	%ebx
               	cmpl	$0x14, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x10, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0xf, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rax
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%r11
               	retq
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
